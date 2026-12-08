//! What FreyaCMS does for a plugin while it runs. Each request names an operation (`db.select`,
//! `mail.send`), and each is checked against the permissions an administrator approved.

use std::pin::Pin;
use std::time::Duration;

use laravel::mail::{self, Message};
use serde_json::{Value, json};

use crate::actions::blocks::{self, Block};
use crate::actions::plugins::{self, database, fields};
use crate::actions::templates;
use crate::models::{Menu, Plugin, Post};
use crate::support::plugins::{Host, Permissions, RuntimeError};

const MAX_MAILS_PER_CALL: usize = 10;
const MAX_EVENTS_PER_CALL: usize = 50;
const MAX_PAYLOAD_BYTES: usize = 64 * 1024;
const FILTER_LIMIT: Duration = Duration::from_secs(5);

pub struct PluginHost<'a> {
    plugin: &'a Plugin,
    granted: Permissions,
    /// How many plugins deep this call is: a filter's answer can't ask for filters of its own.
    depth: u8,
    mails: usize,
    events: usize,
}

impl<'a> PluginHost<'a> {
    pub fn new(plugin: &'a Plugin, granted: Permissions, depth: u8) -> Self {
        Self {
            plugin,
            granted,
            depth,
            mails: 0,
            events: 0,
        }
    }
}

impl Host for PluginHost<'_> {
    async fn handle(&mut self, request: Value) -> Result<Value, String> {
        let operation = request.get("op").and_then(Value::as_str).unwrap_or_default().to_owned();

        match operation.as_str() {
            operation if operation.starts_with("db.") => {
                if !self.granted.database {
                    return Err("this plugin was not granted a database".into());
                }

                database::run(&self.plugin.manifest, operation, &request).await
            }
            "mail.send" => self.send_mail(&request).await,
            "event.emit" => self.emit(&request).await,
            "filter.apply" => self.apply_filter(&request).await,
            "random.token" => Ok(json!({ "token": laravel::str::random(40).to_lowercase() })),
            "posts.list" => published_posts().await,
            "templates.list" => page_templates().await,
            "templates.blocks" => self.template_blocks(&request).await,
            "menus.list" => menus().await,
            "log" => {
                let message: String = text(&request, "message").chars().take(500).collect();
                tracing::info!(plugin = %self.plugin.slug, "{message}");

                Ok(Value::Null)
            }
            other => Err(format!("unknown operation \"{other}\"")),
        }
    }
}

impl PluginHost<'_> {
    /// Queue one email. The body is sanitized like a block, and a rolled back call sends nothing.
    async fn send_mail(&mut self, request: &Value) -> Result<Value, String> {
        if !self.granted.mail {
            return Err("this plugin was not granted mail".into());
        }

        self.mails += 1;
        if self.mails > MAX_MAILS_PER_CALL {
            return Err(format!(
                "a plugin can send at most {MAX_MAILS_PER_CALL} emails per call"
            ));
        }

        let to = text(request, "to");
        let subject: String = text(request, "subject")
            .chars()
            .filter(|c| !c.is_control())
            .take(200)
            .collect();
        if !is_email(&to) || subject.trim().is_empty() {
            return Err("an email needs a valid recipient and a subject".into());
        }

        let html = blocks::clean_mail_html(&text(request, "html"));
        let plain = match text(request, "text") {
            given if !given.is_empty() => given,
            _ => blocks::strip_tags(&html),
        };

        mail::to(to.as_str())
            .queue(Message::new().subject(subject).html(html).text(plain))
            .await
            .map_err(|error| {
                tracing::warn!(plugin = %self.plugin.slug, %error, "a plugin's email could not be queued");
                "the email could not be queued".to_owned()
            })?;

        Ok(json!({ "queued": true }))
    }

    /// Announce one of the events the manifest lists under `emits`, as `<slug>.<event>`.
    async fn emit(&mut self, request: &Value) -> Result<Value, String> {
        let event = text(request, "event");
        let payload = request.get("payload").cloned().unwrap_or(Value::Null);

        if !self.plugin.manifest.emits.contains(&event) {
            return Err(format!("the manifest's emits doesn't list \"{event}\""));
        }
        if payload.to_string().len() > MAX_PAYLOAD_BYTES {
            return Err("the event's payload is too large".into());
        }

        self.events += 1;
        if self.events > MAX_EVENTS_PER_CALL {
            return Err(format!(
                "a plugin can announce at most {MAX_EVENTS_PER_CALL} events per call"
            ));
        }

        plugins::announce_named(&format!("{}.{event}", self.plugin.slug), payload).await;

        Ok(Value::Null)
    }

    /// Pass a value through every other enabled plugin that answers this plugin's filter, in the
    /// order they were installed. A plugin that fails leaves the value as it was.
    async fn apply_filter(&mut self, request: &Value) -> Result<Value, String> {
        if self.depth > 0 {
            return Err("a filter's answer can't apply filters of its own".into());
        }

        let filter = format!("{}.{}", self.plugin.slug, text(request, "name"));
        let mut value = request.get("value").cloned().unwrap_or(Value::Null);
        let mut answered = 0;

        let others = plugins::enabled().await.map_err(|error| error.to_string())?;

        for other in others
            .iter()
            .filter(|other| other.id != self.plugin.id && other.manifest.answers(&filter))
        {
            let input = json!({
                "filter": filter,
                "value": value,
                "settings": other.settings,
                "plugin": plugins::context(other),
            });

            match answer(other, input, self.depth + 1).await {
                Ok(Ok(output)) => {
                    if let Some(changed) = output.get("value") {
                        value = changed.clone();
                    }
                    answered += 1;
                }
                Ok(Err(error)) => {
                    tracing::warn!(plugin = %other.slug, %filter, %error, "a plugin failed to answer a filter");
                }
                Err(error) => {
                    tracing::warn!(plugin = %other.slug, %filter, %error, "a plugin failed to answer a filter");
                }
            }
        }

        Ok(json!({ "value": value, "answered": answered }))
    }

    /// This plugin's own blocks inside a page template, in reading order, so the plugin can draw
    /// them for the request it is answering instead of once per block.
    async fn template_blocks(&self, request: &Value) -> Result<Value, String> {
        let id = request.get("id").and_then(Value::as_u64).unwrap_or(0);
        let template = templates::find(id)
            .await
            .map_err(|error| error.to_string())?
            .ok_or("there is no such template")?;

        let mut frame: Vec<Block> = serde_json::from_value(template.blocks).map_err(|error| error.to_string())?;
        let own: Vec<Value> = blocks::leaves_mut(&mut frame)
            .into_iter()
            .filter_map(|block| match block {
                Block::Plugin {
                    id,
                    plugin,
                    block: name,
                    data,
                    ..
                } if *plugin == self.plugin.slug => {
                    let kind = self.plugin.manifest.block(name)?;
                    Some(json!({ "id": id, "block": name, "data": fields::clean(&kind.fields, data) }))
                }
                _ => None,
            })
            .collect();

        Ok(json!({ "blocks": own }))
    }
}

type Answer<'a> = Pin<Box<dyn Future<Output = laravel::Result<Result<Value, RuntimeError>>> + Send + 'a>>;

/// Boxed because a plugin's call can lead to another plugin's call, which is a future inside itself.
fn answer(plugin: &Plugin, input: Value, depth: u8) -> Answer<'_> {
    Box::pin(async move { plugins::call_at(plugin, "on_filter", &input, FILTER_LIMIT, depth).await })
}

/// The site's published posts and pages, for a plugin that links its own records to them.
async fn published_posts() -> Result<Value, String> {
    let posts = Post::query()
        .filter(Post::is_published() & Post::is_template.eq(false))
        .order_by(Post::published_at.desc())
        .limit(500)
        .get()
        .await
        .map_err(|error| error.to_string())?;

    let posts: Vec<Value> = posts
        .iter()
        .map(|post| {
            let path = if post.is_page() {
                format!("/{}", post.slug)
            } else {
                format!("/blog/{}", post.slug)
            };

            json!({
                "id": post.id,
                "kind": if post.is_page() { "page" } else { "post" },
                "title": post.title,
                "slug": post.slug,
                "excerpt": post.excerpt,
                "path": path,
            })
        })
        .collect();

    Ok(json!({ "posts": posts }))
}

/// The page templates a plugin can frame its pages with, and the layout each one brings.
async fn page_templates() -> Result<Value, String> {
    let templates = templates::choices().await.map_err(|error| error.to_string())?;

    Ok(json!({ "templates": templates }))
}

/// The site's menus, for a plugin that shows one of them around its own pages.
async fn menus() -> Result<Value, String> {
    let menus = Menu::query()
        .order_by(Menu::name)
        .get()
        .await
        .map_err(|error| error.to_string())?;

    let menus: Vec<Value> = menus
        .iter()
        .map(|menu| json!({ "id": menu.id, "name": menu.name, "location": menu.location }))
        .collect();

    Ok(json!({ "menus": menus }))
}

fn text(request: &Value, key: &str) -> String {
    request.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn is_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };

    value.len() <= 254
        && !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && value
            .chars()
            .all(|c| c.is_ascii_graphic() && !matches!(c, '<' | '>' | ',' | ';' | '"'))
        && !domain.contains('@')
}

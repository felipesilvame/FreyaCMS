//! Requests to the URLs a plugin declares: its pages on the site, its screens in the admin, and its
//! API. FreyaCMS matches the route, checks who is asking, hands the plugin a description of the
//! request, and turns the plugin's answer into a response it has checked itself.

use std::collections::HashSet;

use laravel::cookie::Cookie;
use laravel::head::schema::Thing;
use laravel::head::{self, Head, OgImage, Robots};
use laravel::http::{IntoResponse, Method};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use crate::actions::blocks::{self, Block};
use crate::actions::plugins::{self, REQUEST_LIMIT};
use crate::actions::{menus, templates};
use crate::models::{ContentWidth, Plugin, Post, SiteSettings, User};
use crate::support::Locale;
use crate::support::plugins::{Area, Verb};

/// The cookie that recognises a returning visitor, so a guest's cart is still there next week.
const VISITOR_COOKIE: &str = "visitor";
const MAX_SESSION_BYTES: usize = 8 * 1024;

/// What a plugin may answer with besides pages and JSON: feeds and exports, never HTML or scripts.
const BODY_TYPES: [&str; 7] = [
    "text/plain",
    "text/csv",
    "text/xml",
    "application/xml",
    "application/rss+xml",
    "application/atom+xml",
    "application/json",
];

/// Serve `path` (relative to the area's prefix) from the plugin, or answer 404, 403 or 405.
pub async fn dispatch(request: &Request, plugin: &Plugin, area: Area, path: &str) -> laravel::Result<Response> {
    laravel::abort_unless(plugin.enabled, 404)?;

    let path = format!("/{}", path.trim_matches('/'));
    let verb = match *request.method() {
        Method::GET | Method::HEAD => Verb::Get,
        Method::POST => Verb::Post,
        Method::PUT => Verb::Put,
        Method::PATCH => Verb::Patch,
        Method::DELETE => Verb::Delete,
        _ => return Err(laravel::abort(405)),
    };

    let Some((route, parameters)) = plugin.manifest.route(area, verb, &path) else {
        let status = if plugin.manifest.knows_path(area, &path) {
            405
        } else {
            404
        };
        return Err(laravel::abort(status));
    };

    let user: Option<User> = match area {
        Area::Api => None,
        Area::Site | Area::Admin => request.user().await?,
    };
    let capabilities = user
        .as_ref()
        .map(|user| plugins::capabilities(plugin, user))
        .unwrap_or_default();

    if area == Area::Admin {
        let allowed = route
            .capability
            .as_ref()
            .is_some_and(|name| capabilities.contains(name));
        laravel::abort_unless(allowed, 403)?;
    }
    if route.auth && user.is_none() {
        return Ok(Redirect::to("/login").into_response());
    }

    let visitor = (area == Area::Site).then(|| {
        request
            .cookie(VISITOR_COOKIE)
            .filter(|id| is_visitor_id(id))
            .unwrap_or_else(|| laravel::str::random(32).to_lowercase())
    });
    let session_key = format!("plugins.{}", plugin.slug);
    let session = request.session().ok();

    let mut input = json!({
        "route": route.name,
        "area": area,
        "method": verb.name(),
        "path": path,
        "url": request.url(),
        "params": parameters.into_iter().map(|(name, value)| (name, json!(value))).collect::<Map<String, Value>>(),
        "query": query(request.uri().query().unwrap_or_default()),
        "input": request.parse::<Map<String, Value>>().unwrap_or_default(),
        "user": user.as_ref().map(|user| json!({
            "id": user.id,
            "name": user.name,
            "email": user.email,
            "role": user.role,
            "capabilities": capabilities,
        })),
        "visitor": visitor,
        "session": session.and_then(|session| session.get::<Value>(&session_key)),
        "settings": plugin.settings,
        "locale": Locale::of(request),
        "plugin": plugins::context(plugin),
    });

    if area == Area::Api {
        input["body"] = json!(request.content().map(|body| String::from_utf8_lossy(body).into_owned()));
        input["bearer"] = json!(request.bearer_token());
        input["headers"] = Value::Object(headers(request));
        input["ip"] = json!(request.ip().to_string());
    }

    let output = match plugins::call(plugin, "handle_request", &input, REQUEST_LIMIT).await? {
        Ok(output) => output,
        Err(error) => {
            tracing::warn!(plugin = %plugin.slug, route = %route.name, %error, "a plugin failed to answer a request");
            return Err(laravel::abort(502));
        }
    };

    if let Some(session) = session
        && let Some(state) = output.get("session")
    {
        if state.is_null() {
            session.forget(&session_key);
        } else if state.to_string().len() <= MAX_SESSION_BYTES {
            session.put(&session_key, state);
        }
    }

    let response = respond(request, plugin, area, &output).await?;

    Ok(match visitor {
        Some(id) => response.with_cookie(Cookie::new(VISITOR_COOKIE, id).forever()),
        None => response,
    })
}

async fn respond(request: &Request, plugin: &Plugin, area: Area, output: &Value) -> laravel::Result<Response> {
    let status = output["status"]
        .as_u64()
        .and_then(|status| u16::try_from(status).ok())
        .filter(|status| (200..600).contains(status));

    if let Some(errors) = output["errors"].as_object().filter(|errors| !errors.is_empty()) {
        let mut invalid = InvalidInput::new();
        for (field, message) in errors.iter().take(100) {
            invalid.add(field, text(message, 300));
        }

        return Err(invalid.into());
    }

    if let Some(message) = output["flash"].as_str()
        && area != Area::Api
    {
        inertia::flash("toast", text(&json!(message), 300))?;
    }

    if let Some(target) = output["redirect"].as_str() {
        return redirect(request, plugin, target);
    }

    if let Some(page) = output.get("page").filter(|_| area == Area::Site) {
        return site_page(plugin, page, status.unwrap_or(200)).await;
    }

    if let Some(screen) = output.get("admin").filter(|_| area == Area::Admin) {
        let mut screen = screen.clone();
        clean_markup(&mut screen, &plugin.slug);

        let title = text(&screen["title"], 120);
        head::merge(Head::new().title(if title.is_empty() { &plugin.name } else { &title }));

        return Ok(inertia::render(
            "Admin/Plugins/Screen",
            props! {
                plugin => json!({
                    "slug": plugin.slug,
                    "name": plugin.name,
                    "version": plugin.version,
                    "admin": plugin.admin_prefix(),
                }),
                screen,
            },
        )
        .with_status(status.unwrap_or(200))
        .into_response());
    }

    if let Some(body) = output.get("json") {
        return Ok((StatusCode::from_u16(status.unwrap_or(200))?, Json(body.clone())).into_response());
    }

    if let Some(body) = output["body"].as_str() {
        let requested = output["content_type"].as_str().unwrap_or("text/plain");
        let content_type = BODY_TYPES
            .into_iter()
            .find(|allowed| *allowed == requested)
            .unwrap_or("text/plain");

        let mut response = (StatusCode::from_u16(status.unwrap_or(200))?, body.to_owned())
            .into_response()
            .with_header("content-type", format!("{content_type}; charset=utf-8"))
            .with_header("x-content-type-options", "nosniff");

        if let Some(name) = output["download"].as_str() {
            let name: String = name
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                .take(100)
                .collect();
            response = response.with_header("content-disposition", format!("attachment; filename=\"{name}\""));
        }

        return Ok(response);
    }

    match status {
        Some(204) | None if area == Area::Api => Ok(StatusCode::NO_CONTENT.into_response()),
        Some(status) if status >= 400 => Err(laravel::abort(status)),
        _ => Err(laravel::abort(404)),
    }
}

/// A plugin sends visitors to its own pages, to the rest of the site, or to an outside HTTPS
/// address such as a payment provider's hosted checkout.
fn redirect(request: &Request, plugin: &Plugin, target: &str) -> laravel::Result<Response> {
    let local = blocks::safe_url(target) == target && target.starts_with('/');
    let external = target.starts_with("https://") && blocks::safe_url(target) == target;

    if local {
        return Ok(Redirect::to(target).into_response());
    }
    if !external {
        tracing::warn!(plugin = %plugin.slug, target, "a plugin asked for a redirect FreyaCMS doesn't allow");
        return Err(laravel::abort(502));
    }

    // An Inertia visit can't follow a redirect to another site, so it is told to leave the page instead...
    if request.header("x-inertia").is_some() {
        return Ok(inertia::location(target)?.into_response());
    }

    Ok(Redirect::to(target).into_response())
}

/// A page inside the site's theme. The plugin supplies the content and what search engines and
/// social cards should say about it. It may also name a page template to frame the content, the
/// menus to show around it, and whether the site's header, navigation and footer appear.
async fn site_page(plugin: &Plugin, page: &Value, status: u16) -> laravel::Result<Response> {
    let site = SiteSettings::load().await?;
    let title = text(&page["title"], 200);
    let description = text(&page["description"], 300);

    let mut head = Head::new()
        .exact_title(format!("{title} · {}", site.site_title))
        .og_site_name(&site.site_title);

    head = match page["canonical"]
        .as_str()
        .filter(|path| blocks::safe_url(path) == *path)
    {
        Some(path) => head.canonical_url(laravel::url::to(path)),
        None => head.canonical(),
    };
    if !description.is_empty() {
        head = head.description(&description);
    }
    if let Some(image) = page["image"].as_str().filter(|url| !blocks::safe_url(url).is_empty()) {
        head = head.og_image(OgImage::new(laravel::url::to(image)));
    }
    if page["noindex"] == true || status >= 400 {
        head = head.robots([Robots::NoIndex, Robots::NoFollow]);
    }
    if let Some(schema) = page["schema"].as_object()
        && let Some(kind) = schema.get("@type").and_then(Value::as_str)
    {
        let mut thing = Thing::new(kind);
        for (property, value) in schema.iter().filter(|(property, _)| !property.starts_with('@')) {
            thing = thing.set(property, value);
        }
        head = head.schema(thing);
    }

    head::merge(head);

    let html = blocks::clean_interactive_html(
        page["html"].as_str().unwrap_or_default(),
        &plugin.slug,
        plugin.site_prefix().as_deref(),
    );

    let template = match page["template"].as_u64() {
        Some(id) => templates::find(id).await?,
        None => None,
    };
    // What the plugin says outright wins, then what the template brings, then the site's usual frame.
    let shown = |part: &str, inherited: fn(&Post) -> bool| {
        page[part]
            .as_bool()
            .or(template.as_ref().map(inherited))
            .unwrap_or(true)
    };
    let width = serde_json::from_value::<ContentWidth>(page["width"].clone())
        .ok()
        .or(template.as_ref().map(|template| template.content_width))
        .unwrap_or(ContentWidth::Wide);

    let chrome = json!({
        "show_header": shown("show_header", |template| template.show_header),
        "show_navigation": shown("show_navigation", |template| template.show_navigation),
        "show_footer": shown("show_footer", |template| template.show_footer),
        "menus": menus::chosen(&page["menus"]).await?,
    });
    let show_title = shown("show_title", |template| template.show_title);

    let (html, framed) = match &template {
        Some(template) => (
            String::new(),
            Some(frame(plugin, template, html, &page["blocks"]).await?),
        ),
        None => (html, None),
    };

    Ok(inertia::render(
        "Site/PluginPage",
        props! {
            plugin => json!({ "slug": plugin.slug, "version": plugin.version }),
            page => json!({
                "title": title,
                "html": html,
                "blocks": framed,
                "show_title": show_title,
                "width": width,
            }),
            chrome,
        },
    )
    .with_status(status)
    .into_response())
}

/// The page inside a page template: the template's blocks around the page's own markup, which
/// takes the place of the template's content block. `drawn` holds the markup of the plugin's own
/// blocks in the template, by block id, as the plugin rendered them for this request.
async fn frame(plugin: &Plugin, template: &Post, html: String, drawn: &Value) -> laravel::Result<Vec<Block>> {
    let mount = plugin.site_prefix();
    let mut frame: Vec<Block> = serde_json::from_value(template.blocks.clone())?;
    let mut done = HashSet::new();

    for block in blocks::leaves_mut(&mut frame) {
        if let Block::Plugin {
            id,
            plugin: owner,
            html: shown,
            ..
        } = block
            && *owner == plugin.slug
            && let Some(own) = drawn.get(id.as_str()).and_then(Value::as_str)
        {
            *shown = blocks::clean_interactive_html(own, &plugin.slug, mount.as_deref());
            done.insert(id.clone());
        }
    }

    plugins::render_dynamic_blocks(&mut frame, true, &done).await?;

    let content = if html.trim().is_empty() {
        Vec::new()
    } else {
        vec![Block::Plugin {
            id: "page".into(),
            plugin: plugin.slug.clone(),
            block: "page".into(),
            version: plugin.version.clone(),
            data: Value::Null,
            html,
        }]
    };

    Ok(blocks::compose(frame, content))
}

/// Admin screens are data, drawn by the admin's own components. The few places that carry markup
/// are named `html`, and are sanitized like a block.
fn clean_markup(value: &mut Value, slug: &str) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map.iter_mut() {
                match inner {
                    Value::String(html) if key == "html" => *html = blocks::clean_plugin_html(html, slug),
                    other => clean_markup(other, slug),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| clean_markup(item, slug)),
        _ => {}
    }
}

/// The request's headers, without the ones that carry the visitor's own credentials.
fn headers(request: &Request) -> Map<String, Value> {
    request
        .headers()
        .iter()
        .filter(|(name, _)| {
            !matches!(
                name.as_str(),
                "cookie" | "authorization" | "x-xsrf-token" | "x-csrf-token"
            )
        })
        .filter_map(|(name, value)| Some((name.as_str().to_owned(), json!(value.to_str().ok()?))))
        .collect()
}

/// The query string as text values. A name given twice keeps its last value.
fn query(raw: &str) -> Map<String, Value> {
    raw.split('&')
        .filter(|pair| !pair.is_empty())
        .take(100)
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decode(name), json!(decode(value)))
        })
        .collect()
}

fn decode(encoded: &str) -> String {
    let bytes = encoded.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        let hex = |offset: usize| bytes.get(index + offset).and_then(|byte| (*byte as char).to_digit(16));

        match bytes[index] {
            b'+' => decoded.push(b' '),
            b'%' if hex(1).is_some() && hex(2).is_some() => {
                decoded.push((hex(1).unwrap_or(0) * 16 + hex(2).unwrap_or(0)) as u8);
                index += 2;
            }
            byte => decoded.push(byte),
        }
        index += 1;
    }

    String::from_utf8_lossy(&decoded).trim().to_owned()
}

fn is_visitor_id(id: &str) -> bool {
    id.len() == 32 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

fn text(value: &Value, limit: usize) -> String {
    value.as_str().unwrap_or_default().chars().take(limit).collect()
}

/// The enabled plugin with this slug, if any.
pub async fn named(slug: &str) -> laravel::Result<Option<Plugin>> {
    Ok(plugins::enabled().await?.into_iter().find(|plugin| plugin.slug == slug))
}

/// The enabled plugin serving a first path segment like `shop`, if any.
pub async fn mounted_at(mount: &str) -> laravel::Result<Option<Plugin>> {
    Ok(plugins::enabled()
        .await?
        .into_iter()
        .find(|plugin| plugin.manifest.mount.as_deref() == Some(mount)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_strings_are_decoded_into_text_values() {
        let parsed = query("q=blue+shirt&page=2&tag=a%26b&empty=&bad=%zz&q=red");

        assert_eq!(parsed["q"], "red");
        assert_eq!(parsed["page"], "2");
        assert_eq!(parsed["tag"], "a&b");
        assert_eq!(parsed["empty"], "");
        assert_eq!(parsed["bad"], "%zz");
    }

    #[test]
    fn markup_in_admin_screens_is_sanitized_wherever_it_sits() {
        let mut screen = json!({
            "title": "<b>Orders</b>",
            "view": [{ "type": "html", "html": "<p class=\"shop-note x\">Hi<script>x()</script></p>" }],
        });

        clean_markup(&mut screen, "shop");

        assert_eq!(screen["title"], "<b>Orders</b>");
        assert_eq!(screen["view"][0]["html"], "<p class=\"shop-note\">Hi</p>");
    }
}

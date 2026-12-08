//! The catalog as one visitor asked for it: every product, or those of a category or tag,
//! searched, sorted and cut into pages. The catalog page shows all of its parts in a fixed order,
//! and each part has a block of its own, so a template can arrange them differently.

use serde_json::{Value, json};

use crate::catalog;
use crate::host::{Query, Res, int, table, text};
use crate::util::{Ctx, encode, escape};
use crate::views;

#[derive(Clone, Copy, PartialEq)]
pub enum Taxonomy {
    Category,
    Tag,
}

impl Taxonomy {
    pub fn table(self) -> &'static str {
        match self {
            Self::Category => "categories",
            Self::Tag => "tags",
        }
    }

    /// The table that files products under these terms, and its column naming the term.
    fn links(self) -> (&'static str, &'static str) {
        match self {
            Self::Category => ("product_categories", "category_id"),
            Self::Tag => ("product_tags", "tag_id"),
        }
    }

    /// The part of the address the terms' pages live under: `/shop/category/shirts`.
    pub fn path(self) -> &'static str {
        match self {
            Self::Category => "category",
            Self::Tag => "tag",
        }
    }

    /// Every term, in the order the shop shows them.
    pub fn terms(self) -> Res<Vec<Value>> {
        match self {
            Self::Category => table("categories").order("position", "asc").order("name", "asc").get(),
            Self::Tag => table("tags").order("name", "asc").get(),
        }
    }

    pub fn url(self, ctx: &Ctx, term: &Value) -> String {
        format!("{}/{}/{}", ctx.site, self.path(), text(term, "slug"))
    }
}

pub struct Listing {
    /// The category or tag being browsed, if any.
    pub term: Option<(Taxonomy, Value)>,
    pub search: String,
    pub sort: String,
    pub page: u64,
    pub pages: u64,
    pub products: Vec<Value>,
    /// The address of the listing without its query: `/shop/category/shirts`.
    pub here: String,
}

impl Listing {
    pub fn load(ctx: &Ctx, term: Option<(Taxonomy, Value)>, search: &str, sort: &str, page: u64) -> Res<Self> {
        let within = match &term {
            Some((taxonomy, term)) => {
                let (links, column) = taxonomy.links();
                Some(catalog::linked_products(links, column, int(term, "id"))?)
            }
            None => None,
        };

        let search: String = search.chars().filter(|c| !matches!(c, '%' | '_')).take(80).collect();
        let search = search.trim().to_owned();
        let per_page = ctx.settings.number("products_per_page", 12).clamp(1, 60) as u64;

        let matching = || -> Query {
            let mut query = table("products").eq("status", "active");
            if let Some(ids) = &within {
                query = query.within("id", ids.clone());
            }
            if !search.is_empty() {
                let pattern = format!("%{search}%");
                query = query.any(vec![
                    json!(["name", "like", pattern]),
                    json!(["summary", "like", pattern]),
                    json!(["sku", "=", search]),
                ]);
            }

            query
        };

        let total = matching().count()?.max(0) as u64;
        let ordered = match sort {
            "price_asc" => matching().order("price", "asc"),
            "price_desc" => matching().order("price", "desc"),
            "name" => matching().order("name", "asc"),
            "newest" => matching().order("id", "desc"),
            _ => matching().order("featured", "desc").order("id", "desc"),
        };
        let products = ordered.limit(per_page).offset((page - 1) * per_page).get()?;

        let here = match &term {
            Some((taxonomy, term)) => taxonomy.url(ctx, term),
            None => ctx.site.clone(),
        };

        Ok(Self {
            term,
            search,
            sort: sort.to_owned(),
            page,
            pages: total.div_ceil(per_page).max(1),
            products,
            here,
        })
    }

    pub fn title(&self, ctx: &Ctx) -> String {
        match &self.term {
            Some((_, term)) => text(term, "name").to_owned(),
            None => ctx.settings.text("catalog_title", "Shop"),
        }
    }

    /// What the category being browsed says about itself. Tags and the front page say nothing.
    pub fn description(&self) -> &str {
        self.term
            .as_ref()
            .map(|(_, term)| text(term, "description"))
            .unwrap_or_default()
    }

    /// Whether `term` of `taxonomy` is the one being browsed.
    pub fn is_at(&self, taxonomy: Taxonomy, term: &Value) -> bool {
        self.term
            .as_ref()
            .is_some_and(|(kind, current)| *kind == taxonomy && int(current, "id") == int(term, "id"))
    }

    /// The categories as a row of links, after one that shows everything.
    pub fn chips(&self, ctx: &Ctx) -> Res<String> {
        let chips: String = Taxonomy::Category
            .terms()?
            .iter()
            .map(|category| {
                views::chip(
                    &Taxonomy::Category.url(ctx, category),
                    text(category, "name"),
                    self.is_at(Taxonomy::Category, category),
                )
            })
            .collect();

        Ok(if chips.is_empty() {
            chips
        } else {
            format!(
                r#"<p class="shop-chips">{}{chips}</p>"#,
                views::chip(&ctx.site, "All", self.term.is_none())
            )
        })
    }

    pub fn intro(&self) -> String {
        match self.description() {
            "" => String::new(),
            description => format!(r#"<p class="shop-intro">{}</p>"#, escape(description)),
        }
    }

    /// The search box and the order the products come in.
    pub fn toolbar(&self) -> String {
        let option = |value: &str, label: &str| {
            format!(
                r#"<option value="{value}"{}>{label}</option>"#,
                if self.sort == value { " selected" } else { "" }
            )
        };

        format!(
            r#"<form class="shop-toolbar" method="get" action="{here}"><input class="shop-input shop-search" type="search" name="q" value="{q}" placeholder="Search products" aria-label="Search products"><select class="shop-input" name="sort" aria-label="Sort by" data-autosubmit>{}{}{}{}{}</select><button class="shop-button" type="submit">Search</button></form>"#,
            option("", "Featured"),
            option("newest", "Newest"),
            option("price_asc", "Price: low to high"),
            option("price_desc", "Price: high to low"),
            option("name", "Name"),
            here = escape(&self.here),
            q = escape(&self.search),
        )
    }

    pub fn results(&self, ctx: &Ctx, columns: u64) -> Res<String> {
        if self.products.is_empty() {
            return Ok(r#"<p class="shop-empty">No products found.</p>"#.to_owned());
        }

        views::grid(ctx, &self.products, columns)
    }

    pub fn pager(&self) -> String {
        if self.pages <= 1 {
            return String::new();
        }

        let link = |to: u64, label: &str| {
            format!(
                r#"<a class="shop-button" href="{}?page={to}&sort={}&q={}">{label}</a>"#,
                escape(&self.here),
                encode(&self.sort),
                encode(&self.search)
            )
        };

        format!(
            r#"<nav class="shop-pager" aria-label="Pages">{}<span class="shop-pager-status">Page {} of {}</span>{}</nav>"#,
            if self.page > 1 {
                link(self.page - 1, "← Previous")
            } else {
                String::new()
            },
            self.page,
            self.pages,
            if self.page < self.pages {
                link(self.page + 1, "Next →")
            } else {
                String::new()
            },
        )
    }

    /// The catalog page as the shop lays it out on its own.
    pub fn standard(&self, ctx: &Ctx) -> Res<String> {
        Ok(format!(
            "{}{}{}{}{}",
            self.chips(ctx)?,
            self.intro(),
            self.toolbar(),
            self.results(ctx, 0)?,
            self.pager()
        ))
    }
}

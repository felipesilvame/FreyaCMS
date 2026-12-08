//! A plugin's own tables. The manifest declares them, FreyaCMS creates them, and the plugin reads
//! and writes them with structured requests instead of SQL: every table and column name is checked
//! against the manifest before it reaches a statement, and every value is bound as a parameter.

use laravel::db::sqlx::AssertSqlSafe;
use laravel::db::{self, AnyRow, Driver};
use serde_json::{Map, Value, json};

use crate::support::plugins::{Column, ColumnType, Manifest, Table};

const MAX_ROWS: u64 = 1_000;
const MAX_STRING: usize = 255;
const MAX_TEXT: usize = 1024 * 1024;
const MAX_CONDITIONS: usize = 100;
const MAX_LIST: usize = 1_000;

/// Create the tables the manifest declares, and add the columns and indexes an update introduced.
/// Nothing is ever dropped or retyped here, so an update can't destroy what the plugin stored.
pub async fn sync_schema(manifest: &Manifest) -> laravel::Result<()> {
    let connection = db::default_connection()?;

    for table in &manifest.tables {
        let name = manifest.table_name(&table.name);

        if !connection.schema().has_table(&name).await? {
            connection
                .schema()
                .create(&name, |blueprint| {
                    blueprint.id();
                    for column in &table.columns {
                        define(blueprint, column);
                    }
                    blueprint.big_integer("created_at").default(0_i64);
                    blueprint.big_integer("updated_at").default(0_i64);

                    for columns in &table.unique {
                        blueprint.unique(columns.clone()).name(index_name(&name, columns, "u"));
                    }
                    for columns in &table.indexes {
                        blueprint.index(columns.clone()).name(index_name(&name, columns, "i"));
                    }
                })
                .await?;

            continue;
        }

        let existing: Vec<String> = connection
            .schema()
            .columns(&name)
            .await?
            .into_iter()
            .map(|column| column.name)
            .collect();
        let added: Vec<&Column> = table
            .columns
            .iter()
            .filter(|column| !existing.contains(&column.name))
            .collect();

        if !added.is_empty() {
            connection
                .schema()
                .alter(&name, |blueprint| {
                    for column in &added {
                        define(blueprint, column);
                    }
                })
                .await?;
        }

        for (columns, kind) in table
            .unique
            .iter()
            .map(|columns| (columns, "u"))
            .chain(table.indexes.iter().map(|columns| (columns, "i")))
        {
            let index = index_name(&name, columns, kind);

            if connection.schema().has_index(&name, index.as_str()).await? {
                continue;
            }

            connection
                .schema()
                .alter(&name, |blueprint| {
                    if kind == "u" {
                        blueprint.unique(columns.clone()).name(index);
                    } else {
                        blueprint.index(columns.clone()).name(index);
                    }
                })
                .await?;
        }
    }

    Ok(())
}

/// Remove everything the plugin stored in its tables, when the plugin itself is deleted.
pub async fn drop_tables(manifest: &Manifest) -> laravel::Result<()> {
    let connection = db::default_connection()?;

    for table in &manifest.tables {
        connection
            .schema()
            .drop_if_exists(manifest.table_name(&table.name))
            .await?;
    }

    Ok(())
}

fn define(blueprint: &mut laravel::db::schema::Blueprint, column: &Column) {
    let name = column.name.as_str();

    match (column.kind, column.nullable) {
        (ColumnType::String, false) => blueprint.string(name).default(""),
        (ColumnType::String, true) => blueprint.string(name).nullable(),
        (ColumnType::Integer, false) => blueprint.big_integer(name).default(0_i64),
        (ColumnType::Integer, true) => blueprint.big_integer(name).nullable(),
        (ColumnType::Boolean, false) => blueprint.boolean(name).default(false),
        (ColumnType::Boolean, true) => blueprint.boolean(name).nullable(),
        // MySQL can't give these a default, so they are stored as NULL until written...
        (ColumnType::Text | ColumnType::Json, _) => blueprint.long_text(name).nullable(),
    };
}

/// Index names are global on SQLite and capped at 64 characters on MySQL, so they are a hash
/// (FNV-1a, which never changes between Rust releases) of what they cover.
fn index_name(table: &str, columns: &[String], kind: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in format!("{table}:{}", columns.join(",")).bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }

    format!("px{kind}_{hash:016x}")
}

/// Run one `db.*` request from a plugin against its own tables.
pub async fn run(manifest: &Manifest, operation: &str, request: &Value) -> Result<Value, String> {
    let name = request
        .get("table")
        .and_then(Value::as_str)
        .ok_or("the request names no table")?;
    let table = manifest
        .table(name)
        .ok_or_else(|| format!("the plugin declares no table \"{name}\""))?;

    let connection = db::default_connection().map_err(internal)?;
    let query = Query {
        table,
        name: manifest.table_name(name),
        driver: connection.driver(),
    };

    match operation {
        "db.select" => query.select(request).await,
        "db.aggregate" => query.aggregate(request).await,
        "db.insert" => query.insert(request).await,
        "db.update" => query.update(request).await,
        "db.delete" => query.delete(request).await,
        other => Err(format!("unknown database operation \"{other}\"")),
    }
}

/// The rows of a table as the choices of a reference field: each row's id and the column shown for it.
pub async fn choices(manifest: &Manifest, table: &str, display: &str) -> laravel::Result<Vec<Value>> {
    let request = json!({ "table": table, "columns": ["id", display], "order": [[display, "asc"]], "limit": 500 });
    let rows = run(manifest, "db.select", &request)
        .await
        .map_err(laravel::Error::msg)?;

    Ok(rows["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|row| json!({ "value": row["id"], "label": row[display] }))
        .collect())
}

struct Query<'a> {
    table: &'a Table,
    name: String,
    driver: Driver,
}

/// SQL under construction, with the values it binds.
#[derive(Default)]
struct Statement {
    sql: String,
    bindings: Vec<db::Value<'static>>,
}

impl Statement {
    fn starting(sql: String) -> Self {
        Self {
            sql,
            bindings: Vec::new(),
        }
    }

    fn bind(&mut self, value: db::Value<'static>) {
        self.sql.push('?');
        self.bindings.push(value);
    }

    fn query(self) -> laravel::Result<db::AnyQuery<'static>> {
        let mut query = db::default_connection()?.query(AssertSqlSafe(self.sql));
        for value in self.bindings {
            query = query.bind(value);
        }

        Ok(query)
    }
}

impl Query<'_> {
    async fn select(&self, request: &Value) -> Result<Value, String> {
        let columns = match request.get("columns").and_then(Value::as_array) {
            Some(columns) => columns
                .iter()
                .map(|column| self.column(column).map(|(name, _)| name))
                .collect::<Result<Vec<_>, _>>()?,
            None => self.all_columns(),
        };
        if columns.is_empty() {
            return Err("select at least one column".into());
        }

        let mut statement = Statement::default();
        let selected: Vec<String> = columns.iter().map(|column| self.quote(column)).collect();
        statement.sql = format!("SELECT {} FROM {}", selected.join(", "), self.quote(&self.name));

        self.filter(request, &mut statement)?;
        self.order(request, &[], &mut statement)?;
        self.limit(request, &mut statement);

        let rows = statement
            .query()
            .map_err(internal)?
            .use_write_connection()
            .select()
            .await
            .map_err(internal)?;
        let rows = rows
            .iter()
            .map(|row| self.read(row, &columns))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(json!({ "rows": rows }))
    }

    /// Counts and sums, optionally per group: `{"select": [{"fn": "sum", "column": "total", "as": "revenue"}]}`.
    async fn aggregate(&self, request: &Value) -> Result<Value, String> {
        let groups = match request.get("group").and_then(Value::as_array) {
            Some(groups) => groups
                .iter()
                .map(|column| self.column(column).map(|(name, _)| name))
                .collect::<Result<Vec<_>, _>>()?,
            None => Vec::new(),
        };

        let mut selected: Vec<String> = groups.iter().map(|column| self.quote(column)).collect();
        let mut aliases = Vec::new();

        for item in request.get("select").and_then(Value::as_array).into_iter().flatten() {
            let function = item.get("fn").and_then(Value::as_str).unwrap_or_default();
            let alias = item.get("as").and_then(Value::as_str).unwrap_or(function);
            if !is_alias(alias) || self.table.column(alias).is_some() || aliases.iter().any(|(known, _)| known == alias)
            {
                return Err(format!("\"{alias}\" can't name an aggregate"));
            }

            let integer = match self.driver {
                Driver::MySql | Driver::MariaDb => "SIGNED",
                Driver::Postgres => "BIGINT",
                Driver::Sqlite => "INTEGER",
            };
            let numeric = || match self.column(&item["column"])? {
                (name, ColumnType::Integer) => Ok(self.quote(&name)),
                (name, _) => Err(format!("\"{name}\" is not an integer column")),
            };
            let expression = match function {
                "count" => "COUNT(*)".to_owned(),
                "count_distinct" => {
                    let (name, _) = self.column(&item["column"])?;
                    format!("COUNT(DISTINCT {})", self.quote(&name))
                }
                "sum" => format!("COALESCE(CAST(SUM({}) AS {integer}), 0)", numeric()?),
                "min" => format!("CAST(MIN({}) AS {integer})", numeric()?),
                "max" => format!("CAST(MAX({}) AS {integer})", numeric()?),
                other => return Err(format!("unknown aggregate \"{other}\"")),
            };

            selected.push(format!("{expression} AS {}", self.quote(alias)));
            aliases.push((alias.to_owned(), ColumnType::Integer));
        }

        if aliases.is_empty() {
            return Err("an aggregate needs a select list".into());
        }

        let mut statement = Statement::starting(format!(
            "SELECT {} FROM {}",
            selected.join(", "),
            self.quote(&self.name)
        ));
        self.filter(request, &mut statement)?;

        if !groups.is_empty() {
            let grouped: Vec<String> = groups.iter().map(|column| self.quote(column)).collect();
            statement.sql.push_str(&format!(" GROUP BY {}", grouped.join(", ")));
        }

        self.order(request, &aliases, &mut statement)?;
        self.limit(request, &mut statement);

        let rows = statement
            .query()
            .map_err(internal)?
            .use_write_connection()
            .select()
            .await
            .map_err(internal)?;

        let rows = rows
            .iter()
            .map(|row| {
                let mut values = match self.read(row, &groups)? {
                    Value::Object(values) => values,
                    _ => Map::new(),
                };
                for (alias, _) in &aliases {
                    let value: Option<i64> = row.try_get(alias.as_str()).map_err(internal)?;
                    values.insert(alias.clone(), json!(value));
                }
                Ok(Value::Object(values))
            })
            .collect::<Result<Vec<_>, String>>()?;

        Ok(json!({ "rows": rows }))
    }

    async fn insert(&self, request: &Value) -> Result<Value, String> {
        let values = request
            .get("values")
            .and_then(Value::as_object)
            .ok_or("insert needs values")?;
        let ignore = request.get("on_conflict").and_then(Value::as_str) == Some("ignore");
        let now = now();

        let mut columns = Vec::new();
        let mut statement = Statement::default();
        let mut placeholders = Statement::default();

        for (name, value) in values {
            let (name, kind) = self.writable(name)?;
            if !columns.is_empty() {
                placeholders.sql.push_str(", ");
            }
            columns.push(self.quote(&name));
            placeholders.bind(self.binding(&name, kind, value)?);
        }
        for timestamp in ["created_at", "updated_at"] {
            if !columns.is_empty() {
                placeholders.sql.push_str(", ");
            }
            columns.push(self.quote(timestamp));
            placeholders.bind(db::Value::BigInteger(Some(now)));
        }

        let verb = match (ignore, self.driver) {
            (false, _) => "INSERT",
            (true, Driver::Sqlite) => "INSERT OR IGNORE",
            (true, _) => "INSERT IGNORE",
        };
        statement.sql = format!(
            "{verb} INTO {} ({}) VALUES ({})",
            self.quote(&self.name),
            columns.join(", "),
            placeholders.sql
        );
        statement.bindings = placeholders.bindings;

        if ignore {
            let inserted = statement
                .query()
                .map_err(internal)?
                .insert()
                .await
                .map_err(|error| self.explain(error))?;

            return Ok(json!({ "inserted": inserted.rows_affected() > 0 }));
        }

        if matches!(self.driver, Driver::Sqlite | Driver::Postgres) {
            statement.sql.push_str(" RETURNING id");
        }

        let id = statement
            .query()
            .map_err(internal)?
            .insert_returning_id()
            .await
            .map_err(|error| self.explain(error))?;

        Ok(json!({ "id": id }))
    }

    /// `set` replaces values and `increment` adds to integer columns inside the statement, so a guarded
    /// update like "take 2 from stock where stock >= 2" can't be undercut by another request.
    async fn update(&self, request: &Value) -> Result<Value, String> {
        let mut statement = Statement::starting(format!("UPDATE {} SET ", self.quote(&self.name)));
        let mut assigned = 0;

        for (name, value) in request.get("set").and_then(Value::as_object).into_iter().flatten() {
            let (name, kind) = self.writable(name)?;
            statement.sql.push_str(&format!("{} = ", self.quote(&name)));
            statement.bind(self.binding(&name, kind, value)?);
            statement.sql.push_str(", ");
            assigned += 1;
        }

        for (name, amount) in request
            .get("increment")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let (name, kind) = self.writable(name)?;
            let amount = amount.as_i64().filter(|_| kind == ColumnType::Integer);
            let Some(amount) = amount else {
                return Err(format!("\"{name}\" can't be incremented by that"));
            };

            let column = self.quote(&name);
            statement.sql.push_str(&format!("{column} = {column} + "));
            statement.bind(db::Value::BigInteger(Some(amount)));
            statement.sql.push_str(", ");
            assigned += 1;
        }

        if assigned == 0 {
            return Err("update needs set or increment".into());
        }

        statement.sql.push_str(&format!("{} = ", self.quote("updated_at")));
        statement.bind(db::Value::BigInteger(Some(now())));

        self.require_filter(request)?;
        self.filter(request, &mut statement)?;

        let affected = statement
            .query()
            .map_err(internal)?
            .update()
            .await
            .map_err(|error| self.explain(error))?;

        Ok(json!({ "affected": affected }))
    }

    async fn delete(&self, request: &Value) -> Result<Value, String> {
        let mut statement = Statement::starting(format!("DELETE FROM {}", self.quote(&self.name)));

        self.require_filter(request)?;
        self.filter(request, &mut statement)?;

        let affected = statement.query().map_err(internal)?.delete().await.map_err(internal)?;

        Ok(json!({ "affected": affected }))
    }

    /// A write without conditions changes every row, so the plugin has to say that is what it wants.
    fn require_filter(&self, request: &Value) -> Result<(), String> {
        let filtered = request
            .get("where")
            .and_then(Value::as_array)
            .is_some_and(|conditions| !conditions.is_empty());

        if filtered || request.get("all") == Some(&Value::Bool(true)) {
            Ok(())
        } else {
            Err("a write without \"where\" needs \"all\": true".into())
        }
    }

    fn filter(&self, request: &Value, statement: &mut Statement) -> Result<(), String> {
        let Some(conditions) = request.get("where").and_then(Value::as_array) else {
            return Ok(());
        };
        if conditions.is_empty() {
            return Ok(());
        }

        statement.sql.push_str(" WHERE ");
        let mut budget = MAX_CONDITIONS;

        self.conditions(conditions, " AND ", statement, &mut budget)
    }

    fn conditions(
        &self,
        conditions: &[Value],
        joiner: &str,
        statement: &mut Statement,
        budget: &mut usize,
    ) -> Result<(), String> {
        for (index, condition) in conditions.iter().enumerate() {
            if index > 0 {
                statement.sql.push_str(joiner);
            }

            *budget = budget.checked_sub(1).ok_or("the query has too many conditions")?;

            let group = ["or", "and"].into_iter().find_map(|key| {
                let inner = condition.get(key)?.as_array()?;
                Some((if key == "or" { " OR " } else { " AND " }, inner))
            });

            match group {
                Some((_, inner)) if inner.is_empty() => statement.sql.push_str("1 = 1"),
                Some((inner_joiner, inner)) => {
                    statement.sql.push('(');
                    self.conditions(inner, inner_joiner, statement, budget)?;
                    statement.sql.push(')');
                }
                None => self.condition(condition, statement)?,
            }
        }

        Ok(())
    }

    /// One comparison: `["price", ">=", 1000]`, `["sku", "in", ["A", "B"]]`, `["sale_price", "null"]`.
    fn condition(&self, condition: &Value, statement: &mut Statement) -> Result<(), String> {
        let parts = condition.as_array().ok_or("a condition is [column, operator, value]")?;
        let (name, kind) = self.column(parts.first().unwrap_or(&Value::Null))?;
        let operator = parts.get(1).and_then(Value::as_str).unwrap_or_default();
        let value = parts.get(2).unwrap_or(&Value::Null);
        let column = self.quote(&name);

        match operator {
            "null" => statement.sql.push_str(&format!("{column} IS NULL")),
            "not_null" => statement.sql.push_str(&format!("{column} IS NOT NULL")),
            "=" | "!=" | "<" | "<=" | ">" | ">=" => {
                if value.is_null() {
                    return Err(format!("compare \"{name}\" to null with the null operator"));
                }
                let operator = if operator == "!=" { "<>" } else { operator };
                statement.sql.push_str(&format!("{column} {operator} "));
                statement.bind(self.binding(&name, kind, value)?);
            }
            "like" => {
                let pattern = value.as_str().ok_or("like takes a text pattern")?;
                if !matches!(kind, ColumnType::String | ColumnType::Text) {
                    return Err(format!("\"{name}\" is not text"));
                }
                statement.sql.push_str(&format!("{column} LIKE "));
                statement.bind(db::Value::Text(Some(pattern.to_owned().into())));
            }
            "in" | "not_in" => {
                let list = value.as_array().ok_or("in takes a list")?;
                if list.len() > MAX_LIST {
                    return Err(format!("a list holds at most {MAX_LIST} values"));
                }
                if list.is_empty() {
                    statement.sql.push_str(if operator == "in" { "1 = 0" } else { "1 = 1" });
                    return Ok(());
                }

                let negation = if operator == "in" { "" } else { "NOT " };
                statement.sql.push_str(&format!("{column} {negation}IN ("));
                for (index, item) in list.iter().enumerate() {
                    if index > 0 {
                        statement.sql.push_str(", ");
                    }
                    statement.bind(self.binding(&name, kind, item)?);
                }
                statement.sql.push(')');
            }
            other => return Err(format!("unknown operator \"{other}\"")),
        }

        Ok(())
    }

    fn order(
        &self,
        request: &Value,
        aliases: &[(String, ColumnType)],
        statement: &mut Statement,
    ) -> Result<(), String> {
        let Some(order) = request.get("order").and_then(Value::as_array) else {
            return Ok(());
        };

        let mut terms = Vec::new();
        for term in order {
            let name = term.get(0).unwrap_or(term);
            let column = match name.as_str() {
                Some(alias) if aliases.iter().any(|(known, _)| known == alias) => alias.to_owned(),
                _ => self.column(name)?.0,
            };
            let direction = match term.get(1).and_then(Value::as_str) {
                Some("desc") => "DESC",
                _ => "ASC",
            };
            terms.push(format!("{} {direction}", self.quote(&column)));
        }

        if !terms.is_empty() {
            statement.sql.push_str(&format!(" ORDER BY {}", terms.join(", ")));
        }

        Ok(())
    }

    fn limit(&self, request: &Value, statement: &mut Statement) {
        let limit = request
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(MAX_ROWS)
            .min(MAX_ROWS);
        let offset = request.get("offset").and_then(Value::as_u64).unwrap_or(0);

        statement.sql.push_str(&format!(" LIMIT {limit} OFFSET {offset}"));
    }

    fn all_columns(&self) -> Vec<String> {
        std::iter::once("id".to_owned())
            .chain(self.table.columns.iter().map(|column| column.name.clone()))
            .chain(["created_at".to_owned(), "updated_at".to_owned()])
            .collect()
    }

    /// A column of this table, by a name the plugin sent.
    fn column(&self, name: &Value) -> Result<(String, ColumnType), String> {
        let name = name.as_str().ok_or("a column name must be text")?;
        let kind = self
            .table
            .column(name)
            .ok_or_else(|| format!("table \"{}\" has no column \"{name}\"", self.table.name))?;

        Ok((name.to_owned(), kind))
    }

    /// The columns a plugin sets itself. The id and both timestamps belong to FreyaCMS.
    fn writable(&self, name: &str) -> Result<(String, ColumnType), String> {
        self.table
            .columns
            .iter()
            .find(|column| column.name == name)
            .map(|column| (column.name.clone(), column.kind))
            .ok_or_else(|| format!("table \"{}\" has no writable column \"{name}\"", self.table.name))
    }

    fn binding(&self, name: &str, kind: ColumnType, value: &Value) -> Result<db::Value<'static>, String> {
        let nullable = self
            .table
            .columns
            .iter()
            .find(|column| column.name == name)
            .is_some_and(|column| column.nullable || matches!(column.kind, ColumnType::Text | ColumnType::Json));
        let wrong = || format!("\"{name}\" does not take {value}");

        if value.is_null() && kind != ColumnType::Json {
            return match (nullable, kind) {
                (false, _) => Err(format!("\"{name}\" can't be null")),
                (true, ColumnType::Integer) => Ok(db::Value::BigInteger(None)),
                (true, ColumnType::Boolean) => Ok(db::Value::Boolean(None)),
                (true, _) => Ok(db::Value::Text(None)),
            };
        }

        match kind {
            ColumnType::Integer => value
                .as_i64()
                .map(|number| db::Value::BigInteger(Some(number)))
                .ok_or_else(wrong),
            ColumnType::Boolean => value
                .as_bool()
                .map(|flag| db::Value::Boolean(Some(flag)))
                .ok_or_else(wrong),
            ColumnType::String | ColumnType::Text => {
                let text = value.as_str().ok_or_else(wrong)?;
                let limit = if kind == ColumnType::String {
                    MAX_STRING
                } else {
                    MAX_TEXT
                };
                if text.chars().count() > limit {
                    return Err(format!("\"{name}\" holds at most {limit} characters"));
                }

                Ok(db::Value::Text(Some(text.to_owned().into())))
            }
            ColumnType::Json => {
                let text = value.to_string();
                if text.len() > MAX_TEXT {
                    return Err(format!("\"{name}\" is too large"));
                }

                Ok(db::Value::Text(Some(text.into())))
            }
        }
    }

    fn read(&self, row: &AnyRow, columns: &[String]) -> Result<Value, String> {
        let mut values = Map::new();

        for column in columns {
            let name = column.as_str();
            let value = match self.table.column(name) {
                Some(ColumnType::Integer) => json!(row.try_get::<Option<i64>>(name).map_err(internal)?),
                Some(ColumnType::Boolean) => json!(row.try_get::<Option<bool>>(name).map_err(internal)?),
                Some(ColumnType::String) => json!(row.try_get::<Option<String>>(name).map_err(internal)?),
                Some(ColumnType::Text) => json!(
                    row.try_get::<Option<String>>(name)
                        .map_err(internal)?
                        .unwrap_or_default()
                ),
                Some(ColumnType::Json) => row
                    .try_get::<Option<String>>(name)
                    .map_err(internal)?
                    .and_then(|text| serde_json::from_str(&text).ok())
                    .unwrap_or(Value::Null),
                None => Value::Null,
            };
            values.insert(column.clone(), value);
        }

        Ok(Value::Object(values))
    }

    fn quote(&self, identifier: &str) -> String {
        match self.driver {
            Driver::MySql | Driver::MariaDb => format!("`{identifier}`"),
            _ => format!("\"{identifier}\""),
        }
    }

    /// Duplicate keys are the plugin's to handle, so they get a message it can match on.
    fn explain(&self, error: laravel::Error) -> String {
        if db::is_unique_violation(&error) {
            return "unique: a row with these values already exists".into();
        }

        internal(error)
    }
}

fn is_alias(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn now() -> i64 {
    laravel::now().timestamp().as_second()
}

/// Database errors can quote other tables' data, so the plugin only learns that the query failed.
fn internal(error: laravel::Error) -> String {
    tracing::warn!(%error, "a plugin's database request failed");

    "the database refused the request".into()
}

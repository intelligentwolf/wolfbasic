use crate::error::RuntimeError;
use crate::value::Variant;
use mysql::prelude::Queryable;
use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataBackendKind {
    Sqlite,
    MariaDb,
    RestApi,
    JsonFile,
    CsvFile,
}

#[derive(Debug, Clone, Default)]
pub struct DataConfig {
    pub connect: String,
    pub connection_string: String,
    pub database_name: String,
    pub record_source: String,
    pub headers: String,
    pub method: String,
    pub user_name: String,
    pub password: String,
    pub read_only: bool,
    pub bof_action: i64,
    pub eof_action: i64,
}

impl DataConfig {
    pub fn effective_conn(&self) -> &str {
        if !self.connection_string.trim().is_empty() {
            self.connection_string.trim()
        } else if !self.database_name.trim().is_empty() {
            self.database_name.trim()
        } else {
            let conn = self.connect.trim();
            let low = conn.to_ascii_lowercase();
            if low.starts_with("http://")
                || low.starts_with("https://")
                || low.starts_with("api:")
                || low.starts_with("mariadb://")
                || low.starts_with("mysql://")
                || low.starts_with("sqlite://")
                || low.contains('=')
                || low.ends_with(".json")
                || low.ends_with(".csv")
                || low.ends_with(".db")
                || low.ends_with(".sqlite")
                || low.ends_with(".sqlite3")
            {
                conn
            } else {
                ""
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum RowIdentity {
    SqliteRowId(i64),
    MariaDbPk(Vec<(String, Variant)>),
    ApiId(Option<String>),
    Index,
}

pub fn detect_backend(cfg: &DataConfig) -> DataBackendKind {
    let hint = cfg.connect.trim().to_ascii_lowercase();
    if hint.contains("mariadb") || hint.contains("mysql") {
        return DataBackendKind::MariaDb;
    }
    if hint.contains("sqlite") {
        return DataBackendKind::Sqlite;
    }
    if hint.contains("api") || hint.contains("http") || hint.contains("rest") {
        return DataBackendKind::RestApi;
    }
    if hint.contains("json") {
        return DataBackendKind::JsonFile;
    }
    if hint.contains("csv") {
        return DataBackendKind::CsvFile;
    }

    let conn = cfg.effective_conn().to_ascii_lowercase();
    if conn.starts_with("http://") || conn.starts_with("https://") || conn.starts_with("api:") {
        return DataBackendKind::RestApi;
    }
    if conn.starts_with("mariadb://")
        || conn.starts_with("mysql://")
        || conn.contains("provider=mariadb")
        || conn.contains("provider=mysql")
        || ((conn.contains("server=") || conn.contains("host=")) && conn.contains("database="))
    {
        return DataBackendKind::MariaDb;
    }
    if conn.ends_with(".json") {
        return DataBackendKind::JsonFile;
    }
    if conn.ends_with(".csv") {
        return DataBackendKind::CsvFile;
    }
    DataBackendKind::Sqlite
}

/// Parses a MariaDB/MySQL URL (`mariadb://...` / `mysql://...`) or semicolon key-value string
/// (`Server=...;Port=...;Database=...;Uid=...;Pwd=...`) into `mysql::OptsBuilder`.
pub fn parse_mariadb_opts(
    conn_str: &str,
    user_fallback: &str,
    pass_fallback: &str,
) -> Result<mysql::OptsBuilder, RuntimeError> {
    let trimmed = conn_str.trim();
    if trimmed.is_empty() {
        return Err(RuntimeError::invalid_proc_call(
            "MariaDB connection string cannot be empty",
        ));
    }

    let low = trimmed.to_ascii_lowercase();
    if low.starts_with("mariadb://") || low.starts_with("mysql://") {
        let normalized = if low.starts_with("mariadb://") {
            format!("mysql://{}", &trimmed["mariadb://".len()..])
        } else {
            trimmed.to_string()
        };
        let opts = mysql::Opts::from_url(&normalized).map_err(|e| {
            RuntimeError::new(3021, format!("Invalid MariaDB URL `{trimmed}`: {e}"))
        })?;
        let has_user = opts.get_user().is_some();
        let has_pass = opts.get_pass().is_some();
        let mut builder = mysql::OptsBuilder::from_opts(opts);
        if !has_user && !user_fallback.is_empty() {
            builder = builder.user(Some(user_fallback));
        }
        if !has_pass && !pass_fallback.is_empty() {
            builder = builder.pass(Some(pass_fallback));
        }
        return Ok(builder);
    }

    let mut host = String::from("127.0.0.1");
    let mut port: u16 = 3306;
    let mut db: Option<String> = None;
    let mut user: Option<String> = None;
    let mut pass: Option<String> = None;
    let mut use_ssl = false;

    for part in trimmed.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        let kl = k.trim().to_ascii_lowercase();
        let val = v.trim().to_string();
        match kl.as_str() {
            "server" | "host" | "data source" | "addr" | "address" => host = val,
            "port" => {
                port = val.parse::<u16>().map_err(|_| {
                    RuntimeError::new(3021, format!("Invalid MariaDB port `{val}`"))
                })?;
            }
            "database" | "db" | "initial catalog" => {
                if !val.is_empty() {
                    db = Some(val);
                }
            }
            "uid" | "user" | "user id" | "username" => {
                if !val.is_empty() {
                    user = Some(val);
                }
            }
            "pwd" | "password" => {
                if !val.is_empty() {
                    pass = Some(val);
                }
            }
            "sslmode" | "ssl" => {
                let vl = val.to_ascii_lowercase();
                use_ssl = vl == "required" || vl == "true" || vl == "1" || vl == "verify-ca";
            }
            _ => {}
        }
    }

    if user.is_none() && !user_fallback.is_empty() {
        user = Some(user_fallback.to_string());
    }
    if pass.is_none() && !pass_fallback.is_empty() {
        pass = Some(pass_fallback.to_string());
    }

    let mut builder = mysql::OptsBuilder::new()
        .ip_or_hostname(Some(host))
        .tcp_port(port)
        .db_name(db)
        .user(user)
        .pass(pass);
    if use_ssl {
        builder = builder.ssl_opts(Some(mysql::SslOpts::default()));
    }
    Ok(builder)
}

pub struct DataSourceState {
    pub config: DataConfig,
    pub backend: DataBackendKind,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Variant>>,
    pub row_keys: Vec<RowIdentity>,
    pub cursor: isize,
    pub edit_mode: i64, // 0=None, 1=Edit, 2=AddNew
    pub pending_row: Option<Vec<Variant>>,
    pub dirty: bool,
    pub table_name: Option<String>,
    pub pk_cols: Vec<String>,
    pub no_match: bool,
    pub last_error: String,
    sqlite_conn: Option<rusqlite::Connection>,
    sqlite_key: String,
    mariadb_conn: Option<mysql::Conn>,
    mariadb_key: String,
}

impl Default for DataSourceState {
    fn default() -> Self {
        Self {
            config: DataConfig::default(),
            backend: DataBackendKind::Sqlite,
            columns: Vec::new(),
            rows: Vec::new(),
            row_keys: Vec::new(),
            cursor: -1,
            edit_mode: 0,
            pending_row: None,
            dirty: false,
            table_name: None,
            pk_cols: Vec::new(),
            no_match: false,
            last_error: String::new(),
            sqlite_conn: None,
            sqlite_key: String::new(),
            mariadb_conn: None,
            mariadb_key: String::new(),
        }
    }
}

impl DataSourceState {
    pub fn record_count(&self) -> usize {
        self.rows.len()
    }

    pub fn bof(&self) -> bool {
        self.rows.is_empty() || self.cursor < 0
    }

    pub fn eof(&self) -> bool {
        self.rows.is_empty() || (self.cursor as usize) >= self.rows.len()
    }

    pub fn absolute_position(&self) -> i64 {
        if self.edit_mode == 2 {
            return (self.rows.len() + 1) as i64;
        }
        if self.bof() || self.eof() {
            -1
        } else {
            (self.cursor + 1) as i64
        }
    }

    pub fn field_index(&self, key: &Variant) -> Result<usize, RuntimeError> {
        match key {
            Variant::String(name) => self
                .columns
                .iter()
                .position(|c| c.eq_ignore_ascii_case(name))
                .ok_or_else(|| RuntimeError::new(3265, format!("Field `{name}` not found"))),
            other => {
                let idx = other.to_i64()?;
                if idx < 0 || (idx as usize) >= self.columns.len() {
                    return Err(RuntimeError::subscript_out_of_range());
                }
                Ok(idx as usize)
            }
        }
    }

    pub fn get_field(&self, idx: usize) -> Result<Variant, RuntimeError> {
        if let Some(ref pend) = self.pending_row {
            return Ok(pend.get(idx).cloned().unwrap_or(Variant::Empty));
        }
        if self.bof() || self.eof() {
            return Err(RuntimeError::new(3021, "No current record"));
        }
        Ok(self.rows[self.cursor as usize]
            .get(idx)
            .cloned()
            .unwrap_or(Variant::Empty))
    }

    pub fn set_field(&mut self, idx: usize, val: Variant) -> Result<(), RuntimeError> {
        if self.config.read_only {
            return Err(RuntimeError::new(3027, "Cannot update. Database or object is read-only"));
        }
        if idx >= self.columns.len() {
            return Err(RuntimeError::subscript_out_of_range());
        }
        if self.edit_mode == 0 {
            if self.bof() || self.eof() {
                return Err(RuntimeError::new(3021, "No current record"));
            }
            self.edit_mode = 1;
            self.pending_row = Some(self.rows[self.cursor as usize].clone());
        }
        if let Some(ref mut pend) = self.pending_row {
            if pend.len() <= idx {
                pend.resize(self.columns.len(), Variant::Empty);
            }
            pend[idx] = val;
            self.dirty = true;
        }
        Ok(())
    }

    pub fn move_first(&mut self) {
        self.cursor = if self.rows.is_empty() { -1 } else { 0 };
    }

    pub fn move_last(&mut self) {
        self.cursor = if self.rows.is_empty() {
            -1
        } else {
            (self.rows.len() - 1) as isize
        };
    }

    pub fn move_previous(&mut self) {
        if self.rows.is_empty() || self.cursor <= 0 {
            self.cursor = -1;
        } else {
            self.cursor -= 1;
        }
    }

    pub fn move_next(&mut self) {
        if self.rows.is_empty() || self.cursor < 0 {
            self.cursor = 0;
        } else {
            self.cursor = (self.cursor + 1).min(self.rows.len() as isize);
        }
    }

    /// UI navigator `<` step respecting `BOFAction`.
    pub fn nav_previous(&mut self) {
        if self.rows.is_empty() {
            self.cursor = -1;
            return;
        }
        if self.cursor <= 0 {
            if self.config.bof_action == 0 {
                self.cursor = 0;
            } else {
                self.cursor = -1;
            }
        } else {
            self.cursor -= 1;
        }
    }

    /// UI navigator `>` step respecting `EOFAction` (`0=MoveLast`, `1=EOF`, `2=AddNew`).
    pub fn nav_next(&mut self) -> Result<(), RuntimeError> {
        if self.rows.is_empty() {
            if self.config.eof_action == 2 && !self.config.read_only {
                self.add_new()?;
            } else {
                self.cursor = 0;
            }
            return Ok(());
        }
        if self.cursor < 0 {
            self.cursor = 0;
        } else if (self.cursor as usize) + 1 >= self.rows.len() {
            match self.config.eof_action {
                0 => self.cursor = (self.rows.len() - 1) as isize,
                2 if !self.config.read_only => self.add_new()?,
                _ => self.cursor = self.rows.len() as isize,
            }
        } else {
            self.cursor += 1;
        }
        Ok(())
    }

    pub fn move_by(&mut self, offset: isize) {
        if self.rows.is_empty() {
            self.cursor = -1;
            return;
        }
        let target = self.cursor + offset;
        if target < 0 {
            self.cursor = -1;
        } else if (target as usize) >= self.rows.len() {
            self.cursor = self.rows.len() as isize;
        } else {
            self.cursor = target;
        }
    }

    pub fn add_new(&mut self) -> Result<(), RuntimeError> {
        if self.config.read_only {
            return Err(RuntimeError::new(3027, "Cannot update. Database or object is read-only"));
        }
        self.edit_mode = 2;
        self.pending_row = Some(vec![Variant::Empty; self.columns.len()]);
        self.dirty = true;
        Ok(())
    }

    pub fn edit(&mut self) -> Result<(), RuntimeError> {
        if self.config.read_only {
            return Err(RuntimeError::new(3027, "Cannot update. Database or object is read-only"));
        }
        if self.bof() || self.eof() {
            return Err(RuntimeError::new(3021, "No current record"));
        }
        self.edit_mode = 1;
        self.pending_row = Some(self.rows[self.cursor as usize].clone());
        Ok(())
    }

    pub fn cancel_update(&mut self) {
        self.edit_mode = 0;
        self.pending_row = None;
        self.dirty = false;
    }

    pub fn find_first(&mut self, criteria: &str) -> bool {
        let trimmed = criteria.trim();
        let (col_part, is_neq, val_part) = if let Some((l, r)) = trimmed.split_once("<>") {
            (l.trim(), true, r.trim())
        } else if let Some((l, r)) = trimmed.split_once('=') {
            (l.trim(), false, r.trim())
        } else {
            self.no_match = true;
            return false;
        };
        let Some(col_idx) = self
            .columns
            .iter()
            .position(|c| c.eq_ignore_ascii_case(col_part))
        else {
            self.no_match = true;
            return false;
        };
        let expected = val_part
            .trim_matches('\'')
            .trim_matches('"')
            .to_string();
        for (i, row) in self.rows.iter().enumerate() {
            let cell = row.get(col_idx).map(Variant::to_vb_string).unwrap_or_default();
            let matched = cell.eq_ignore_ascii_case(&expected);
            if (!is_neq && matched) || (is_neq && !matched) {
                self.cursor = i as isize;
                self.no_match = false;
                return true;
            }
        }
        self.no_match = true;
        false
    }

    pub fn execute_sql(&mut self, sql: &str) -> Result<(), RuntimeError> {
        self.backend = detect_backend(&self.config);
        match self.backend {
            DataBackendKind::Sqlite => {
                self.ensure_sqlite_conn()?;
                let conn = self.sqlite_conn.as_ref().unwrap();
                conn.execute_batch(sql)
                    .map_err(|e| RuntimeError::new(3078, format!("SQLite Execute error: {e}")))?;
                Ok(())
            }
            DataBackendKind::MariaDb => {
                self.ensure_mariadb_conn()?;
                let conn = self.mariadb_conn.as_mut().unwrap();
                conn.query_drop(sql)
                    .map_err(|e| RuntimeError::new(3078, format!("MariaDB Execute error: {e}")))?;
                Ok(())
            }
            _ => Err(RuntimeError::invalid_proc_call(
                "Execute SQL is only supported for SQLite and MariaDB data sources",
            )),
        }
    }

    pub fn refresh(&mut self) -> Result<(), RuntimeError> {
        self.last_error.clear();
        self.no_match = false;
        self.cancel_update();
        self.backend = detect_backend(&self.config);
        let res = match self.backend {
            DataBackendKind::Sqlite => self.refresh_sqlite(),
            DataBackendKind::MariaDb => self.refresh_mariadb(),
            DataBackendKind::RestApi => self.refresh_rest_api(),
            DataBackendKind::JsonFile => self.refresh_json_file(),
            DataBackendKind::CsvFile => self.refresh_csv_file(),
        };
        if let Err(ref e) = res {
            self.last_error = e.description.clone();
        } else {
            self.cursor = if self.rows.is_empty() { -1 } else { 0 };
        }
        res
    }

    pub fn update(&mut self) -> Result<(), RuntimeError> {
        if self.config.read_only {
            return Err(RuntimeError::new(3027, "Cannot update. Database or object is read-only"));
        }
        if self.edit_mode == 0 {
            return Ok(());
        }
        let pend = self.pending_row.take().unwrap_or_else(|| vec![Variant::Empty; self.columns.len()]);
        let is_add = self.edit_mode == 2;
        self.edit_mode = 0;
        self.dirty = false;

        match self.backend {
            DataBackendKind::Sqlite => self.commit_sqlite(is_add, pend),
            DataBackendKind::MariaDb => self.commit_mariadb(is_add, pend),
            DataBackendKind::RestApi => self.commit_rest_api(is_add, pend),
            DataBackendKind::JsonFile => {
                self.apply_local_commit(is_add, pend);
                self.save_json_file()
            }
            DataBackendKind::CsvFile => {
                self.apply_local_commit(is_add, pend);
                self.save_csv_file()
            }
        }
    }

    pub fn delete(&mut self) -> Result<(), RuntimeError> {
        if self.config.read_only {
            return Err(RuntimeError::new(3027, "Cannot delete. Database or object is read-only"));
        }
        if self.bof() || self.eof() {
            return Err(RuntimeError::new(3021, "No current record"));
        }
        let idx = self.cursor as usize;
        match self.backend {
            DataBackendKind::Sqlite => {
                let tbl = self
                    .table_name
                    .clone()
                    .ok_or_else(|| RuntimeError::new(3027, "RecordSource is a read-only query"))?;
                let RowIdentity::SqliteRowId(rowid) = self.row_keys[idx] else {
                    return Err(RuntimeError::new(3027, "Row has no SQLite rowid"));
                };
                self.ensure_sqlite_conn()?;
                let conn = self.sqlite_conn.as_ref().unwrap();
                let sql = format!("DELETE FROM {} WHERE rowid = ?1", quote_sqlite_ident(&tbl));
                conn.execute(&sql, [rowid])
                    .map_err(|e| RuntimeError::new(3078, format!("SQLite Delete error: {e}")))?;
            }
            DataBackendKind::MariaDb => {
                let tbl = self
                    .table_name
                    .clone()
                    .ok_or_else(|| RuntimeError::new(3027, "RecordSource is a read-only query"))?;
                let RowIdentity::MariaDbPk(pk_pairs) = self.row_keys[idx].clone() else {
                    return Err(RuntimeError::new(3027, "Row has no MariaDB key"));
                };
                if pk_pairs.is_empty() {
                    return Err(RuntimeError::new(3027, "Table requires a primary key for Delete"));
                }
                let clauses: Vec<String> = pk_pairs
                    .iter()
                    .map(|(col, _)| format!("{} = ?", quote_mysql_ident(col)))
                    .collect();
                let params: Vec<mysql::Value> =
                    pk_pairs.iter().map(|(_, v)| variant_to_mysql(v)).collect();
                self.ensure_mariadb_conn()?;
                let conn = self.mariadb_conn.as_mut().unwrap();
                let sql = format!(
                    "DELETE FROM {} WHERE {}",
                    quote_mysql_ident(&tbl),
                    clauses.join(" AND ")
                );
                conn.exec_drop(&sql, mysql::Params::Positional(params))
                    .map_err(|e| RuntimeError::new(3078, format!("MariaDB Delete error: {e}")))?;
            }
            DataBackendKind::RestApi => {
                let base = strip_api_prefix(self.config.effective_conn());
                let url = match &self.row_keys[idx] {
                    RowIdentity::ApiId(Some(id)) => format!("{}/{}", base.trim_end_matches('/'), id),
                    _ => base.to_string(),
                };
                let agent = build_http_agent();
                let mut req = agent.delete(&url);
                for (k, v) in parse_http_headers(&self.config) {
                    req = req.header(&k, &v);
                }
                req.call()
                    .map_err(|e| RuntimeError::new(35754, format!("API Delete failed: {e}")))?;
            }
            DataBackendKind::JsonFile | DataBackendKind::CsvFile => {}
        }

        self.rows.remove(idx);
        self.row_keys.remove(idx);
        if self.rows.is_empty() {
            self.cursor = -1;
        } else if idx >= self.rows.len() {
            self.cursor = (self.rows.len() - 1) as isize;
        }
        match self.backend {
            DataBackendKind::JsonFile => self.save_json_file()?,
            DataBackendKind::CsvFile => self.save_csv_file()?,
            _ => {}
        }
        Ok(())
    }

    fn apply_local_commit(&mut self, is_add: bool, pend: Vec<Variant>) {
        if is_add {
            self.rows.push(pend);
            self.row_keys.push(RowIdentity::Index);
            self.cursor = (self.rows.len() - 1) as isize;
        } else if !self.bof() && !self.eof() {
            self.rows[self.cursor as usize] = pend;
        }
    }

    fn ensure_sqlite_conn(&mut self) -> Result<(), RuntimeError> {
        let mut path_str = self.config.effective_conn().to_string();
        if path_str.is_empty() {
            path_str = ":memory:".to_string();
        } else if let Some(rest) = strip_prefix_ci(&path_str, "sqlite://") {
            path_str = rest.to_string();
        } else if let Some(ds) = extract_kv_ci(&path_str, "data source") {
            path_str = ds;
        }
        if self.sqlite_conn.is_some() && self.sqlite_key == path_str {
            return Ok(());
        }
        let conn = if path_str == ":memory:" {
            rusqlite::Connection::open_in_memory()
        } else {
            rusqlite::Connection::open(&path_str)
        }
        .map_err(|e| RuntimeError::new(3024, format!("SQLite open `{path_str}` failed: {e}")))?;
        self.sqlite_conn = Some(conn);
        self.sqlite_key = path_str;
        Ok(())
    }

    fn refresh_sqlite(&mut self) -> Result<(), RuntimeError> {
        self.ensure_sqlite_conn()?;
        let rs = self.config.record_source.trim().to_string();
        if rs.is_empty() {
            self.columns.clear();
            self.rows.clear();
            self.row_keys.clear();
            self.table_name = None;
            return Ok(());
        }
        let conn = self.sqlite_conn.as_ref().unwrap();
        let is_sql = starts_with_sql_keyword(&rs);
        let (sql, has_rowid) = if is_sql {
            self.table_name = None;
            (rs, false)
        } else {
            self.table_name = Some(rs.clone());
            (
                format!("SELECT rowid, * FROM {}", quote_sqlite_ident(&rs)),
                true,
            )
        };
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| RuntimeError::new(3078, format!("SQLite query failed: {e}")))?;
        let col_names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
        let start_col = if has_rowid { 1 } else { 0 };
        let visible_cols = col_names.get(start_col..).unwrap_or(&[]).to_vec();

        let mut rows_out = Vec::new();
        let mut keys_out = Vec::new();
        let mut qrows = stmt
            .query([])
            .map_err(|e| RuntimeError::new(3078, format!("SQLite execute failed: {e}")))?;
        while let Some(r) = qrows
            .next()
            .map_err(|e| RuntimeError::new(3078, format!("SQLite row read failed: {e}")))?
        {
            let key = if has_rowid {
                RowIdentity::SqliteRowId(r.get::<_, i64>(0).unwrap_or(0))
            } else {
                RowIdentity::Index
            };
            let mut vals = Vec::with_capacity(visible_cols.len());
            for i in start_col..col_names.len() {
                let vr = r
                    .get_ref(i)
                    .map_err(|e| RuntimeError::new(3078, format!("SQLite column failed: {e}")))?;
                vals.push(sqlite_val_to_variant(vr));
            }
            keys_out.push(key);
            rows_out.push(vals);
        }

        self.columns = visible_cols;
        self.rows = rows_out;
        self.row_keys = keys_out;
        Ok(())
    }

    fn commit_sqlite(&mut self, is_add: bool, pend: Vec<Variant>) -> Result<(), RuntimeError> {
        let tbl = self
            .table_name
            .clone()
            .ok_or_else(|| RuntimeError::new(3027, "RecordSource is a read-only query"))?;
        self.ensure_sqlite_conn()?;
        let conn = self.sqlite_conn.as_ref().unwrap();
        let col_sql: Vec<String> = self.columns.iter().map(|c| quote_sqlite_ident(c)).collect();
        let sql_params: Vec<rusqlite::types::Value> = pend.iter().map(variant_to_sqlite).collect();

        if is_add {
            let placeholders: Vec<String> = (1..=col_sql.len()).map(|i| format!("?{i}")).collect();
            let sql = format!(
                "INSERT INTO {} ({}) VALUES ({})",
                quote_sqlite_ident(&tbl),
                col_sql.join(", "),
                placeholders.join(", ")
            );
            conn.execute(&sql, rusqlite::params_from_iter(sql_params.iter()))
                .map_err(|e| RuntimeError::new(3078, format!("SQLite Insert error: {e}")))?;
            let new_rowid = conn.last_insert_rowid();
            self.rows.push(pend);
            self.row_keys.push(RowIdentity::SqliteRowId(new_rowid));
            self.cursor = (self.rows.len() - 1) as isize;
        } else {
            if self.bof() || self.eof() {
                return Err(RuntimeError::new(3021, "No current record"));
            }
            let idx = self.cursor as usize;
            let RowIdentity::SqliteRowId(rowid) = self.row_keys[idx] else {
                return Err(RuntimeError::new(3027, "Row has no SQLite rowid"));
            };
            let sets: Vec<String> = col_sql
                .iter()
                .enumerate()
                .map(|(i, c)| format!("{c} = ?{}", i + 1))
                .collect();
            let mut all_params = sql_params;
            all_params.push(rusqlite::types::Value::Integer(rowid));
            let sql = format!(
                "UPDATE {} SET {} WHERE rowid = ?{}",
                quote_sqlite_ident(&tbl),
                sets.join(", "),
                all_params.len()
            );
            conn.execute(&sql, rusqlite::params_from_iter(all_params.iter()))
                .map_err(|e| RuntimeError::new(3078, format!("SQLite Update error: {e}")))?;
            self.rows[idx] = pend;
        }
        Ok(())
    }

    fn ensure_mariadb_conn(&mut self) -> Result<(), RuntimeError> {
        let key = format!(
            "{}|{}|{}",
            self.config.effective_conn(),
            self.config.user_name,
            self.config.password
        );
        if self.mariadb_conn.is_some() && self.mariadb_key == key {
            return Ok(());
        }
        let opts = parse_mariadb_opts(
            self.config.effective_conn(),
            &self.config.user_name,
            &self.config.password,
        )?;
        let conn = mysql::Conn::new(opts)
            .map_err(|e| RuntimeError::new(3024, format!("MariaDB connection failed: {e}")))?;
        self.mariadb_conn = Some(conn);
        self.mariadb_key = key;
        Ok(())
    }

    fn refresh_mariadb(&mut self) -> Result<(), RuntimeError> {
        self.ensure_mariadb_conn()?;
        let rs = self.config.record_source.trim().to_string();
        if rs.is_empty() {
            self.columns.clear();
            self.rows.clear();
            self.row_keys.clear();
            self.table_name = None;
            return Ok(());
        }
        let conn = self.mariadb_conn.as_mut().unwrap();
        let is_sql = starts_with_sql_keyword(&rs);
        let mut pk_cols = Vec::new();
        let sql = if is_sql {
            self.table_name = None;
            rs
        } else {
            self.table_name = Some(rs.clone());
            let pk_sql = format!(
                "SHOW KEYS FROM {} WHERE Key_name = 'PRIMARY'",
                quote_mysql_ident(&rs)
            );
            if let Ok(iter) = conn.query_iter(&pk_sql) {
                for row in iter.flatten() {
                    let col_names: Vec<String> = row
                        .columns_ref()
                        .iter()
                        .map(|c| c.name_str().to_string())
                        .collect();
                    let raw = row.unwrap_raw();
                    if let Some(pos) = col_names
                        .iter()
                        .position(|n| n.eq_ignore_ascii_case("Column_name"))
                        && let Some(Some(v)) = raw.get(pos)
                    {
                        pk_cols.push(mysql_val_to_variant(Some(v.clone())).to_vb_string());
                    }
                }
            }
            format!("SELECT * FROM {}", quote_mysql_ident(&rs))
        };
        self.pk_cols = pk_cols.clone();

        let mut columns = Vec::new();
        let mut rows_out = Vec::new();
        let mut keys_out = Vec::new();
        let result = conn
            .query_iter(&sql)
            .map_err(|e| RuntimeError::new(3078, format!("MariaDB query failed: {e}")))?;

        for r in result {
            let row = r.map_err(|e| RuntimeError::new(3078, format!("MariaDB row error: {e}")))?;
            if columns.is_empty() {
                columns = row
                    .columns_ref()
                    .iter()
                    .map(|c| c.name_str().to_string())
                    .collect();
            }
            let raw = row.unwrap_raw();
            let vals: Vec<Variant> = raw.into_iter().map(mysql_val_to_variant).collect();
            let key = if self.table_name.is_some() {
                let mut pairs = Vec::new();
                for pk in &pk_cols {
                    if let Some(ci) = columns.iter().position(|c| c.eq_ignore_ascii_case(pk)) {
                        pairs.push((columns[ci].clone(), vals[ci].clone()));
                    }
                }
                RowIdentity::MariaDbPk(pairs)
            } else {
                RowIdentity::Index
            };
            keys_out.push(key);
            rows_out.push(vals);
        }

        self.columns = columns;
        self.rows = rows_out;
        self.row_keys = keys_out;
        Ok(())
    }

    fn commit_mariadb(&mut self, is_add: bool, pend: Vec<Variant>) -> Result<(), RuntimeError> {
        let tbl = self
            .table_name
            .clone()
            .ok_or_else(|| RuntimeError::new(3027, "RecordSource is a read-only query"))?;
        if !is_add && (self.bof() || self.eof()) {
            return Err(RuntimeError::new(3021, "No current record"));
        }
        self.ensure_mariadb_conn()?;
        let idx = self.cursor as usize;
        let pk_snapshot = if !is_add {
            let RowIdentity::MariaDbPk(ref pk_pairs) = self.row_keys[idx] else {
                return Err(RuntimeError::new(3027, "Table requires primary key for Update"));
            };
            if pk_pairs.is_empty() {
                return Err(RuntimeError::new(3027, "Table requires a primary key for Update"));
            }
            pk_pairs.clone()
        } else {
            Vec::new()
        };
        let col_sql: Vec<String> = self.columns.iter().map(|c| quote_mysql_ident(c)).collect();
        let placeholders: Vec<&str> = vec!["?"; col_sql.len()];
        let mut params: Vec<mysql::Value> = pend.iter().map(variant_to_mysql).collect();
        let conn = self.mariadb_conn.as_mut().unwrap();

        if is_add {
            let sql = format!(
                "INSERT INTO {} ({}) VALUES ({})",
                quote_mysql_ident(&tbl),
                col_sql.join(", "),
                placeholders.join(", ")
            );
            conn.exec_drop(&sql, mysql::Params::Positional(params))
                .map_err(|e| RuntimeError::new(3078, format!("MariaDB Insert error: {e}")))?;
            let insert_id = conn.last_insert_id();
            let mut pk_pairs = Vec::new();
            let mut updated_pend = pend;
            for pk in &self.pk_cols {
                if let Some(ci) = self.columns.iter().position(|c| c.eq_ignore_ascii_case(pk)) {
                    if matches!(updated_pend[ci], Variant::Empty | Variant::Null) && insert_id > 0 {
                        updated_pend[ci] = Variant::Long(insert_id as i32);
                    }
                    pk_pairs.push((self.columns[ci].clone(), updated_pend[ci].clone()));
                }
            }
            self.rows.push(updated_pend);
            self.row_keys.push(RowIdentity::MariaDbPk(pk_pairs));
            self.cursor = (self.rows.len() - 1) as isize;
        } else {
            let sets: Vec<String> = col_sql.iter().map(|c| format!("{c} = ?")).collect();
            let clauses: Vec<String> = pk_snapshot
                .iter()
                .map(|(col, _)| format!("{} = ?", quote_mysql_ident(col)))
                .collect();
            for (_, pv) in &pk_snapshot {
                params.push(variant_to_mysql(pv));
            }
            let sql = format!(
                "UPDATE {} SET {} WHERE {}",
                quote_mysql_ident(&tbl),
                sets.join(", "),
                clauses.join(" AND ")
            );
            conn.exec_drop(&sql, mysql::Params::Positional(params))
                .map_err(|e| RuntimeError::new(3078, format!("MariaDB Update error: {e}")))?;
            let new_pks: Vec<(String, Variant)> = self
                .pk_cols
                .iter()
                .filter_map(|pk| {
                    self.columns
                        .iter()
                        .position(|c| c.eq_ignore_ascii_case(pk))
                        .map(|ci| (self.columns[ci].clone(), pend[ci].clone()))
                })
                .collect();
            self.rows[idx] = pend;
            self.row_keys[idx] = RowIdentity::MariaDbPk(new_pks);
        }
        Ok(())
    }

    fn refresh_rest_api(&mut self) -> Result<(), RuntimeError> {
        let url = strip_api_prefix(self.config.effective_conn());
        if url.is_empty() {
            return Err(RuntimeError::invalid_proc_call("API URL is empty"));
        }
        let agent = build_http_agent();
        let method = if self.config.method.trim().is_empty() {
            "GET".to_string()
        } else {
            self.config.method.trim().to_ascii_uppercase()
        };
        let hdrs = parse_http_headers(&self.config);
        let mut resp = match method.as_str() {
            "POST" => {
                let mut r = agent.post(url);
                for (k, v) in hdrs {
                    r = r.header(&k, &v);
                }
                r.send("")
            }
            _ => {
                let mut r = agent.get(url);
                for (k, v) in hdrs {
                    r = r.header(&k, &v);
                }
                r.call()
            }
        }
        .map_err(|e| RuntimeError::new(35754, format!("API request failed: {e}")))?;

        let status = resp.status().as_u16();
        let body = resp
            .body_mut()
            .read_to_vec()
            .map_err(|e| RuntimeError::new(35756, format!("API read error: {e}")))?;
        if status >= 400 {
            return Err(RuntimeError::new(35754, format!("API HTTP {status}")));
        }
        let val: serde_json::Value = serde_json::from_slice(&body)
            .map_err(|e| RuntimeError::new(3078, format!("Invalid JSON from API: {e}")))?;
        self.load_json_value(&val)
    }

    fn commit_rest_api(&mut self, is_add: bool, pend: Vec<Variant>) -> Result<(), RuntimeError> {
        let base = strip_api_prefix(self.config.effective_conn());
        let mut map = serde_json::Map::new();
        for (i, col) in self.columns.iter().enumerate() {
            let v = pend.get(i).cloned().unwrap_or(Variant::Null);
            map.insert(col.clone(), variant_to_json(&v));
        }
        let payload = serde_json::Value::Object(map).to_string();
        let agent = build_http_agent();
        let hdrs = parse_http_headers(&self.config);

        if is_add {
            let mut req = agent.post(base).header("Content-Type", "application/json");
            for (k, v) in hdrs {
                req = req.header(&k, &v);
            }
            let mut resp = req
                .send(payload)
                .map_err(|e| RuntimeError::new(35754, format!("API POST failed: {e}")))?;
            let id_opt = resp
                .body_mut()
                .read_to_vec()
                .ok()
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                .and_then(|v| extract_json_id(&v));
            self.rows.push(pend);
            self.row_keys.push(RowIdentity::ApiId(id_opt));
            self.cursor = (self.rows.len() - 1) as isize;
        } else {
            if self.bof() || self.eof() {
                return Err(RuntimeError::new(3021, "No current record"));
            }
            let idx = self.cursor as usize;
            let url = match &self.row_keys[idx] {
                RowIdentity::ApiId(Some(id)) => format!("{}/{}", base.trim_end_matches('/'), id),
                _ => base.to_string(),
            };
            let mut req = agent.put(&url).header("Content-Type", "application/json");
            for (k, v) in hdrs {
                req = req.header(&k, &v);
            }
            req.send(payload)
                .map_err(|e| RuntimeError::new(35754, format!("API PUT failed: {e}")))?;
            self.rows[idx] = pend;
        }
        Ok(())
    }

    fn refresh_json_file(&mut self) -> Result<(), RuntimeError> {
        let path = self.config.effective_conn();
        let bytes = std::fs::read(path)
            .map_err(|_| RuntimeError::file_not_found(path))?;
        let val: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|e| RuntimeError::new(3078, format!("Invalid JSON file `{path}`: {e}")))?;
        self.load_json_value(&val)
    }

    fn save_json_file(&self) -> Result<(), RuntimeError> {
        let path = self.config.effective_conn();
        let arr: Vec<serde_json::Value> = self
            .rows
            .iter()
            .map(|r| {
                let mut m = serde_json::Map::new();
                for (i, c) in self.columns.iter().enumerate() {
                    m.insert(c.clone(), variant_to_json(r.get(i).unwrap_or(&Variant::Null)));
                }
                serde_json::Value::Object(m)
            })
            .collect();
        let pretty = serde_json::to_string_pretty(&arr)
            .map_err(|e| RuntimeError::new(75, format!("JSON serialize failed: {e}")))?;
        std::fs::write(path, pretty)
            .map_err(|e| RuntimeError::new(75, format!("Cannot write `{path}`: {e}")))
    }

    fn load_json_value(&mut self, root: &serde_json::Value) -> Result<(), RuntimeError> {
        let mut cur = root;
        let path = self.config.record_source.trim();
        if !path.is_empty() && !starts_with_sql_keyword(path) {
            for seg in path.split('.') {
                let seg = seg.trim();
                if seg.is_empty() {
                    continue;
                }
                if let Some(next) = cur.get(seg) {
                    cur = next;
                } else {
                    self.columns.clear();
                    self.rows.clear();
                    self.row_keys.clear();
                    return Ok(());
                }
            }
        }

        let items: Vec<&serde_json::Map<String, serde_json::Value>> = match cur {
            serde_json::Value::Array(arr) => arr.iter().filter_map(|v| v.as_object()).collect(),
            serde_json::Value::Object(obj) => vec![obj],
            _ => Vec::new(),
        };

        let mut col_set = BTreeSet::new();
        let mut ordered_cols = Vec::new();
        for obj in &items {
            for k in obj.keys() {
                if col_set.insert(k.clone()) {
                    ordered_cols.push(k.clone());
                }
            }
        }

        let mut rows_out = Vec::with_capacity(items.len());
        let mut keys_out = Vec::with_capacity(items.len());
        for obj in items {
            let mut row = Vec::with_capacity(ordered_cols.len());
            for c in &ordered_cols {
                row.push(obj.get(c).map(json_to_variant).unwrap_or(Variant::Null));
            }
            let id_opt = obj
                .get("id")
                .or_else(|| obj.get("_id"))
                .and_then(|v| match v {
                    serde_json::Value::String(s) => Some(s.clone()),
                    serde_json::Value::Number(n) => Some(n.to_string()),
                    _ => None,
                });
            rows_out.push(row);
            keys_out.push(RowIdentity::ApiId(id_opt));
        }

        self.columns = ordered_cols;
        self.rows = rows_out;
        self.row_keys = keys_out;
        Ok(())
    }

    fn refresh_csv_file(&mut self) -> Result<(), RuntimeError> {
        let path = self.config.effective_conn();
        let content = std::fs::read_to_string(path)
            .map_err(|_| RuntimeError::file_not_found(path))?;
        let parsed = parse_csv(&content);
        if parsed.is_empty() {
            self.columns.clear();
            self.rows.clear();
            self.row_keys.clear();
            return Ok(());
        }
        let cols = parsed[0].clone();
        let mut rows_out = Vec::new();
        let mut keys_out = Vec::new();
        for r in parsed.into_iter().skip(1) {
            let mut vrow = Vec::with_capacity(cols.len());
            for i in 0..cols.len() {
                let s = r.get(i).cloned().unwrap_or_default();
                vrow.push(Variant::String(s));
            }
            rows_out.push(vrow);
            keys_out.push(RowIdentity::Index);
        }
        self.columns = cols;
        self.rows = rows_out;
        self.row_keys = keys_out;
        Ok(())
    }

    fn save_csv_file(&self) -> Result<(), RuntimeError> {
        let path = self.config.effective_conn();
        let mut f = std::fs::File::create(path)
            .map_err(|e| RuntimeError::new(75, format!("Cannot write `{path}`: {e}")))?;
        writeln!(f, "{}", format_csv_row(&self.columns))
            .map_err(|e| RuntimeError::new(75, format!("CSV write failed: {e}")))?;
        for r in &self.rows {
            let cells: Vec<String> = (0..self.columns.len())
                .map(|i| r.get(i).map(Variant::to_vb_string).unwrap_or_default())
                .collect();
            writeln!(f, "{}", format_csv_row(&cells))
                .map_err(|e| RuntimeError::new(75, format!("CSV write failed: {e}")))?;
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct DataManager {
    pub sources: HashMap<(String, usize), DataSourceState>,
}

fn quote_sqlite_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn quote_mysql_ident(name: &str) -> String {
    format!("`{}`", name.replace('`', "``"))
}

fn starts_with_sql_keyword(s: &str) -> bool {
    let low = s.trim_start().to_ascii_lowercase();
    low.starts_with("select ")
        || low.starts_with("with ")
        || low.starts_with("pragma ")
        || low.starts_with("show ")
        || low.starts_with("describe ")
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

fn strip_api_prefix(s: &str) -> &str {
    strip_prefix_ci(s, "api:").unwrap_or(s)
}

fn extract_kv_ci(conn_str: &str, key: &str) -> Option<String> {
    for part in conn_str.split(';') {
        if let Some((k, v)) = part.split_once('=')
            && k.trim().eq_ignore_ascii_case(key)
        {
            return Some(v.trim().to_string());
        }
    }
    None
}

fn build_http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn parse_http_headers(cfg: &DataConfig) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in cfg.headers.lines() {
        for piece in line.split(';') {
            if let Some((k, v)) = piece.split_once(':') {
                let kt = k.trim();
                if !kt.is_empty() {
                    out.push((kt.to_string(), v.trim().to_string()));
                }
            }
        }
    }
    if !cfg.user_name.is_empty()
        && !out.iter().any(|(k, _)| k.eq_ignore_ascii_case("authorization"))
    {
        let creds = format!("{}:{}", cfg.user_name, cfg.password);
        out.push((
            "Authorization".to_string(),
            format!("Basic {}", base64_encode(creds.as_bytes())),
        ));
    }
    out
}

fn base64_encode(input: &[u8]) -> String {
    const TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TBL[((n >> 18) & 0x3F) as usize] as char);
        out.push(TBL[((n >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TBL[((n >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TBL[(n & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn extract_json_id(v: &serde_json::Value) -> Option<String> {
    v.get("id")
        .or_else(|| v.get("_id"))
        .and_then(|val| match val {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
}

fn json_to_variant(v: &serde_json::Value) -> Variant {
    match v {
        serde_json::Value::Null => Variant::Null,
        serde_json::Value::Bool(b) => Variant::Bool(*b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                if i >= i32::MIN as i64 && i <= i32::MAX as i64 {
                    Variant::Long(i as i32)
                } else {
                    Variant::Double(i as f64)
                }
            } else {
                Variant::Double(n.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(s) => Variant::String(s.clone()),
        other => Variant::String(other.to_string()),
    }
}

fn variant_to_json(v: &Variant) -> serde_json::Value {
    match v {
        Variant::Empty | Variant::Null | Variant::Missing => serde_json::Value::Null,
        Variant::Bool(b) => serde_json::Value::Bool(*b),
        Variant::Byte(b) => serde_json::json!(*b),
        Variant::Integer(i) => serde_json::json!(*i),
        Variant::Long(l) => serde_json::json!(*l),
        Variant::Single(f) => serde_json::json!(*f),
        Variant::Double(d) | Variant::Date(d) => serde_json::json!(*d),
        Variant::Currency(c) => serde_json::json!((*c as f64) / 10_000.0),
        Variant::String(s) => serde_json::Value::String(s.clone()),
        other => serde_json::Value::String(other.to_vb_string()),
    }
}

fn sqlite_val_to_variant(v: rusqlite::types::ValueRef<'_>) -> Variant {
    match v {
        rusqlite::types::ValueRef::Null => Variant::Null,
        rusqlite::types::ValueRef::Integer(i) => {
            if i >= i32::MIN as i64 && i <= i32::MAX as i64 {
                Variant::Long(i as i32)
            } else {
                Variant::Double(i as f64)
            }
        }
        rusqlite::types::ValueRef::Real(f) => Variant::Double(f),
        rusqlite::types::ValueRef::Text(b) | rusqlite::types::ValueRef::Blob(b) => {
            Variant::String(String::from_utf8_lossy(b).to_string())
        }
    }
}

fn variant_to_sqlite(v: &Variant) -> rusqlite::types::Value {
    match v {
        Variant::Empty | Variant::Null | Variant::Missing => rusqlite::types::Value::Null,
        Variant::Bool(b) => rusqlite::types::Value::Integer(if *b { 1 } else { 0 }),
        Variant::Byte(b) => rusqlite::types::Value::Integer(*b as i64),
        Variant::Integer(i) => rusqlite::types::Value::Integer(*i as i64),
        Variant::Long(l) => rusqlite::types::Value::Integer(*l as i64),
        Variant::Single(f) => rusqlite::types::Value::Real(*f as f64),
        Variant::Double(d) | Variant::Date(d) => {
            rusqlite::types::Value::Real(*d)
        }
        Variant::Currency(c) => rusqlite::types::Value::Real((*c as f64) / 10_000.0),
        Variant::String(s) => rusqlite::types::Value::Text(s.clone()),
        other => rusqlite::types::Value::Text(other.to_vb_string()),
    }
}

/// Converts a raw `mysql::Value` from MariaDB/MySQL into a Wolf Basic `Variant`.
pub fn mysql_val_to_variant(v: Option<mysql::Value>) -> Variant {
    match v {
        None | Some(mysql::Value::NULL) => Variant::Null,
        Some(mysql::Value::Int(i)) => {
            if i >= i32::MIN as i64 && i <= i32::MAX as i64 {
                Variant::Long(i as i32)
            } else {
                Variant::Double(i as f64)
            }
        }
        Some(mysql::Value::UInt(u)) => {
            if u <= i32::MAX as u64 {
                Variant::Long(u as i32)
            } else {
                Variant::Double(u as f64)
            }
        }
        Some(mysql::Value::Float(f)) => Variant::Single(f),
        Some(mysql::Value::Double(d)) => Variant::Double(d),
        Some(mysql::Value::Bytes(b)) => Variant::String(String::from_utf8_lossy(&b).to_string()),
        Some(mysql::Value::Date(y, m, d, hh, mm, ss, _)) => Variant::String(format!(
            "{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02}"
        )),
        Some(mysql::Value::Time(neg, days, hh, mm, ss, _)) => {
            let sign = if neg { "-" } else { "" };
            let total_h = days as u64 * 24 + hh as u64;
            Variant::String(format!("{sign}{total_h:02}:{mm:02}:{ss:02}"))
        }
    }
}

fn variant_to_mysql(v: &Variant) -> mysql::Value {
    match v {
        Variant::Empty | Variant::Null | Variant::Missing => mysql::Value::NULL,
        Variant::Bool(b) => mysql::Value::Int(if *b { 1 } else { 0 }),
        Variant::Byte(b) => mysql::Value::Int(*b as i64),
        Variant::Integer(i) => mysql::Value::Int(*i as i64),
        Variant::Long(l) => mysql::Value::Int(*l as i64),
        Variant::Single(f) => mysql::Value::Float(*f),
        Variant::Double(d) | Variant::Date(d) => mysql::Value::Double(*d),
        Variant::Currency(c) => mysql::Value::Double((*c as f64) / 10_000.0),
        Variant::String(s) => mysql::Value::Bytes(s.as_bytes().to_vec()),
        other => mysql::Value::Bytes(other.to_vb_string().into_bytes()),
    }
}

fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut cur_row = Vec::new();
    let mut cur_cell = String::new();
    let mut in_quotes = false;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if in_quotes {
            if ch == '"' {
                if chars.get(i + 1) == Some(&'"') {
                    cur_cell.push('"');
                    i += 2;
                    continue;
                }
                in_quotes = false;
            } else {
                cur_cell.push(ch);
            }
        } else if ch == '"' && cur_cell.is_empty() {
            in_quotes = true;
        } else if ch == ',' {
            cur_row.push(std::mem::take(&mut cur_cell));
        } else if ch == '\n' {
            cur_row.push(std::mem::take(&mut cur_cell));
            if !(cur_row.len() == 1 && cur_row[0].is_empty()) {
                rows.push(std::mem::take(&mut cur_row));
            } else {
                cur_row.clear();
            }
        } else if ch != '\r' {
            cur_cell.push(ch);
        }
        i += 1;
    }
    if !cur_cell.is_empty() || !cur_row.is_empty() {
        cur_row.push(cur_cell);
        rows.push(cur_row);
    }
    rows
}

fn format_csv_row(cells: &[String]) -> String {
    let escaped: Vec<String> = cells
        .iter()
        .map(|s| {
            if s.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.clone()
            }
        })
        .collect();
    escaped.join(",")
}

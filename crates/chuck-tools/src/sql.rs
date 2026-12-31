//! ```` ```sql <database> ```` asks a database: an SQLite file, or a server by
//! its address. It becomes the command a person would type, so it is allowed,
//! shown and kept like any other. ```` ```sql ```` alone is a query shown to the user.

use std::path::Path;

/// The rows of an SQLite file with what every Linux has: for a computer without `sqlite3`.
const PY: &str = "import sqlite3,sys
c=sqlite3.connect(sys.argv[1],isolation_level=None);q=\"\"
def show(q):
    r=c.execute(q);h=r.description
    if h:
        t=[[k[0] for k in h]]+[[\"\" if v is None else str(v) for v in x] for x in r.fetchmany(1000)]
        w=[min(60,max(len(x[i]) for x in t)) for i in range(len(h))]
        t.insert(1,[\"-\"*n for n in w])
        for x in t: print(\"  \".join(v.ljust(n) for v,n in zip(x,w)).rstrip())
        print(\"(%d rows)\"%(len(t)-2))
    elif r.rowcount>=0: print(\"(%d rows changed)\"%r.rowcount)
for l in sys.stdin:
    q+=l
    if sqlite3.complete_statement(q): show(q);q=\"\"
if q.strip(): show(q)";

fn quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// `%40` in an address is `@`.
fn plain(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        match (b[i] == b'%').then(|| s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten() {
            Some(c) => (out.push(c), i += 3).1,
            None => (out.push(b[i]), i += 1).1,
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The program that asks this database, with its settings; None when that isn't one.
fn program(db: &str, has: &dyn Fn(&str) -> bool) -> Option<String> {
    const PSQL: &str = "psql -X -v ON_ERROR_STOP=1 -P pager=off";
    let db = db.trim().trim_matches(|c| matches!(c, '"' | '\'' | '`'));
    if db.is_empty() || db.contains('\n') {
        return None;
    }
    if let Some((kind, rest)) = db.split_once("://") {
        return match kind.to_lowercase().split('+').next()? {
            "postgres" | "postgresql" | "pgsql" => Some(format!("{PSQL} {}", quoted(&format!("postgresql://{rest}")))),
            "mysql" | "mariadb" => {
                let (who, at) = rest.rsplit_once('@').unwrap_or(("", rest));
                let (host, name) = at.split_once('/').unwrap_or((at, ""));
                let (host, port) = host.split_once(':').unwrap_or((host, ""));
                let (user, pass) = who.split_once(':').unwrap_or((who, ""));
                let name = name.split('?').next().unwrap_or("");
                let mut c = if pass.is_empty() { String::new() } else { format!("MYSQL_PWD={} ", quoted(&plain(pass))) };
                c.push_str(if has("mariadb") && !has("mysql") { "mariadb --table" } else { "mysql --table" });
                // ("localhost" alone means its socket, whatever the port says)
                for (k, v) in [("-h", host), ("-P", port), ("-u", &plain(user))] {
                    if !v.is_empty() {
                        c.push_str(&format!(" {k} {}", quoted(v)));
                    }
                }
                if !port.is_empty() {
                    c.push_str(" --protocol=TCP");
                }
                if !name.is_empty() {
                    c.push_str(&format!(" {}", quoted(&plain(name))));
                }
                Some(c)
            }
            // (sqlite:///x.db is x.db here, sqlite:////x.db is /x.db)
            "sqlite" | "sqlite3" => program(rest.strip_prefix('/').unwrap_or(rest), has),
            _ => None,
        };
    }
    // the way PHP and libpq write it: pgsql:host=…;dbname=…  host=… dbname=…
    let words = db.strip_prefix("pgsql:").unwrap_or(db);
    if words.contains("dbname=") && !words.starts_with("mysql:") {
        return Some(format!("{PSQL} {}", quoted(&words.replace(';', " "))));
    }
    let file = db.strip_prefix("sqlite:").unwrap_or(db);
    let named = Path::new(file).extension().and_then(|e| e.to_str()).map(str::to_lowercase);
    match named.as_deref() {
        Some("duckdb") => Some(format!("duckdb {}", quoted(file))),
        Some("db" | "sqlite" | "sqlite3" | "db3" | "sdb" | "s3db") => Some(if has("sqlite3") {
            format!("sqlite3 -bail -header -column {}", quoted(file))
        } else {
            format!("python3 -I -c {} {}", quoted(PY), quoted(file))
        }),
        _ => None,
    }
}

/// The reply with every ```` ```sql <database> ```` as the command that asks it.
pub fn asked(reply: &str) -> String {
    let has = |p: &str| std::env::var_os("PATH").is_some_and(|d| std::env::split_paths(&d).any(|d| d.join(p).is_file()));
    asked_with(reply, &has)
}

fn asked_with(reply: &str, has: &dyn Fn(&str) -> bool) -> String {
    if !reply.contains("```sql ") {
        return reply.to_string();
    }
    let (mut out, mut at) = (String::new(), 0);
    for b in crate::tool_blocks(reply, &["sql"]) {
        // ```sql shop.db select * from t``` : on one line too
        let (db, on_line) = match b.arg.split_once(char::is_whitespace) {
            Some((d, q)) if !b.arg.contains("dbname=") => (d, q),
            _ => (b.arg.as_str(), ""),
        };
        let q = format!("{on_line}\n{}", b.body);
        let Some(p) = program(db, has).filter(|_| !q.trim().is_empty()) else { continue };
        let mut end = "SQL".to_string();
        while q.lines().any(|l| l.trim() == end) {
            end.push('_');
        }
        let q = q.trim();
        let stop = if q.ends_with(';') || q.lines().last().is_some_and(|l| l.starts_with(['.', '\\'])) { "" } else { ";" };
        out.push_str(&reply[at..b.start]);
        out.push_str(&format!("```bash\n{p} <<'{end}'\n{q}{stop}\n{end}\n```"));
        at = b.end;
    }
    out.push_str(&reply[at..]);
    out
}

/// A command that asks a database: which one, and its first question.
/// (`psql … <<'SQL'`, `sqlite3 x.db "select 1"`)
pub fn about(cmd: &str) -> Option<(String, String)> {
    use std::sync::LazyLock;
    static HERE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(
        r#"(?s)^(?:MYSQL_PWD=(?:'[^']*'|\S+) )?(psql|mysql|mariadb|sqlite3|duckdb|python3 -I -c 'import sqlite3)\b(.*?) <<'(SQL_*)'\n(.*)$"#).expect("a fixed pattern"));
    let c = HERE.captures(cmd.trim())?;
    let db = c[2].trim_end();
    // (a name with a space stands in quotes)
    let db = match db.strip_suffix('\'') { Some(d) => d.rsplit('\'').next(), None => db.rsplit(' ').next() }.unwrap_or("");
    let db = db.split('?').next().unwrap_or("").rsplit('/').next().unwrap_or("").trim_start_matches("dbname=");
    let mut lines = c[4].lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("--"));
    let opens = |l: &str| ["begin", "start transaction", "set ", "use "].iter().any(|w| l.to_lowercase().starts_with(w));
    let first = lines.clone().find(|l| !opens(l)).or(lines.next()).unwrap_or("");
    Some((db.to_string(), first.trim_end_matches(';').to_string()))
}

/// The command as it is shown: without the little program that stands in for
/// `sqlite3`, and without the password.
pub fn shown(cmd: &str) -> String {
    use std::sync::LazyLock;
    static PASS: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(://[^:/@\s']*:)[^@/\s']+@").expect("a fixed pattern"));
    static ENV: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^MYSQL_PWD=(?:'[^']*'|\S+) ").expect("a fixed pattern"));
    if about(cmd).is_none() {
        return cmd.to_string();
    }
    let (first, rest) = cmd.split_once("<<'").unwrap_or((cmd, ""));
    let first = first.trim_start().replace(&format!("python3 -I -c {} ", quoted(PY)), "sqlite3 ");
    format!("{}<<'{rest}", PASS.replace(&ENV.replace(&first, ""), "$1…@"))
}

/// Does this statement only read?
pub fn reads(statement: &str) -> bool {
    let w = statement.trim_start().split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '\\' | '.' | '+'))).next().unwrap_or("").to_lowercase();
    matches!(w.as_str(), "select" | "with" | "show" | "explain" | "describe" | "desc" | "pragma" | "table" | "values" | ".tables" | ".schema") && !alters(statement)
        || w.starts_with("\\d") || w == "\\l" || w == "\\dt+"
}

fn alters(q: &str) -> bool {
    use std::sync::LazyLock;
    static W: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(
        r#"(?i)\b(?:insert\s+(?:or\s+\w+\s+)?into|update\s+["'`\w.]+\s+(?:as\s+\w+\s+|\w+\s+)?set|delete\s+from|replace\s+into|merge\s+into|(?:alter|create|drop|reindex|cluster)\s+(?:\w+\s+){0,3}(?:table|index|view|database|schema|user|role|sequence|type|function|trigger|column|extension)|truncate\s+[\w"]|setval\s*\(|(?:grant|revoke)\s+\w+)"#).expect("a fixed pattern"));
    W.is_match(q)
}

/// A command that changes what is in a database.
pub fn changes(cmd: &str) -> bool {
    ["psql", "mysql", "mariadb", "sqlite3", "duckdb"].iter().any(|p| cmd.contains(p)) && alters(cmd)
}

/// Is the last thing this command asks a database a question (after changes of its own, too)?
pub fn ends_reading(cmd: &str) -> bool {
    let Some((_, rest)) = about(cmd).and_then(|_| cmd.split_once("<<'")) else { return false };
    rest.split_once('\n').and_then(|(_, q)| q.trim_end().rsplit_once('\n')).is_some_and(|(q, _)| {
        q.split(";\n").map(str::trim).filter(|s| !s.is_empty() && !matches!(s.trim_end_matches(';').to_lowercase().as_str(), "commit" | "rollback" | "end")).last()
            .is_some_and(|s| reads(s.lines().find(|l| !l.trim_start().starts_with("--")).map_or(s, |l| &s[s.find(l).unwrap_or(0)..])))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_database_is_asked_or_told() {
        for q in ["select 1", "  SELECT updated_at, created_by from t", "with x as (select 1) select * from x", "\\d orders", "show tables", "pragma table_info(t)"] {
            assert!(reads(q), "{q}");
        }
        for q in ["update t set a=1", "with x as (delete from t returning id) select * from x", "select setval('s', 5)", "begin", "create table t(a)"] {
            assert!(!reads(q), "{q}");
        }
        assert!(changes("psql shop -c \"update products set stock = 3\"") && changes("sqlite3 a.db 'drop table if exists t; drop table t'") && !changes("grep 'update t set' a.sql"));
        assert!(!changes("psql shop -c 'select updated_at, truncated from t'"));
        let c = |q: &str| turned(&format!("```sql a.db\n{q}\n```")).trim_start_matches("```bash\n").trim_end_matches("\n```").to_string();
        assert!(ends_reading(&c("update t set a=1;\nselect a from t")) && ends_reading(&c("begin;\nupdate t set a=1;\n-- see\nselect a\nfrom t;\ncommit")));
        assert!(!ends_reading(&c("select 1;\nupdate t set a=1")) && !ends_reading("ls"));
    }

    fn turned(t: &str) -> String {
        asked_with(t, &|p| p != "sqlite3")
    }

    #[test]
    fn a_database_is_asked_with_the_program_that_knows_it() {
        let t = turned("See:\n```sql pgsql://shop:s%40p@127.0.0.1:5544/shop\nselect 1;\nselect 2\n```\nand ```x```");
        assert_eq!(t, "See:\n```bash\npsql -X -v ON_ERROR_STOP=1 -P pager=off 'postgresql://shop:s%40p@127.0.0.1:5544/shop' <<'SQL'\nselect 1;\nselect 2;\nSQL\n```\nand ```x```");
        assert_eq!(about(t.split("```bash\n").nth(1).unwrap().split("\n```").next().unwrap()), Some(("shop".into(), "select 1".into())));
        let t = turned("```sql mysql://root:s%40p@localhost:3307/shop?ssl=0\nshow tables\n```");
        assert!(t.contains("MYSQL_PWD='s@p' mysql --table -h 'localhost' -P '3307' -u 'root' --protocol=TCP 'shop' <<'SQL'\nshow tables;\nSQL"), "{t}");
        assert_eq!(about(t.trim_start_matches("```bash\n")).unwrap().0, "shop");
        let t = turned("```sql pgsql://a@h/shop\nbegin;\n-- one too many\ndelete from orders where id = 3;\ncommit\n```");
        assert_eq!(about(t.trim_start_matches("```bash\n")).unwrap().1, "delete from orders where id = 3");
        let t = turned("```sql pgsql:host=127.0.0.1;port=5544;dbname=shop\n\\d orders\n```");
        assert!(t.contains("'host=127.0.0.1 port=5544 dbname=shop' <<'SQL'\n\\d orders\nSQL"), "{t}");
        let t = asked_with("```sql data/my shop.db\nselect 1\n```", &|_| true);
        assert!(!t.contains("bash"), "a name with a space is quoted or not one: {t}");
        assert!(asked_with("```sql data/shop.db select 1```", &|_| true).contains("sqlite3 -bail -header -column 'data/shop.db' <<'SQL'\nselect 1;\nSQL"));
    }

    #[test]
    fn a_query_shown_to_the_user_stays_one() {
        for t in ["```sql\nselect 1\n```", "```sql title=x\nselect 1\n```", "```sql schema.sql\nselect 1\n```", "```write a.md\n```sql a.db\nx\n```\n```", "```sql shop.db\n```"] {
            assert_eq!(turned(t), t);
        }
    }

    #[test]
    fn an_sqlite_file_answers_without_its_program() {
        let d = std::env::temp_dir().join(format!("chuck-sql-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let t = turned("```sql it's.db\ncreate table t(a, b);\ninsert into t values (1, 'x;y'), (2, null);\nselect a, b\n  from t\n```");
        let cmd = t.trim_start_matches("```bash\n").trim_end_matches("```");
        let o = std::process::Command::new(crate::run::shell()).arg("-c").arg(cmd).current_dir(&d).output().unwrap();
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n"), "(2 rows changed)\na  b\n-  ---\n1  x;y\n2\n(2 rows)\n", "{}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(about(cmd).unwrap().1, "create table t(a, b)");
        assert!(shown(cmd).starts_with("sqlite3 'it'\\''s.db' <<'SQL'\ncreate table t(a, b);"), "{}", shown(cmd));
        let c = turned("```sql mysql://root:geheim@h/shop\nselect 1\n```");
        assert!(shown(c.trim_start_matches("```bash\n")).starts_with("mysql --table -h 'h' -u 'root' 'shop' <<"));
        let c = turned("```sql postgres://a:geheim@h/shop\nselect 1\n```");
        assert!(shown(c.trim_start_matches("```bash\n")).contains("'postgresql://a:…@h/shop' <<"));
        assert_eq!(shown("ls -la"), "ls -la");
    }
}

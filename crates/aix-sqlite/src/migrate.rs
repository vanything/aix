use rusqlite::Connection;

use crate::error::DbError;

const MIGRATIONS: &[&str] = &[include_str!("migrations/001_init.sql")];

pub(super) fn apply(conn: &mut Connection) -> Result<(), DbError> {
    let current = version(conn)?;
    if current > MIGRATIONS.len() as i64 {
        return Err(DbError::Migration(format!(
            "database schema version {current} is newer than this build supports ({})",
            MIGRATIONS.len()
        )));
    }
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let transaction = conn.transaction()?;
        transaction.execute_batch(sql)?;
        transaction.pragma_update(None, "user_version", (index + 1) as i64)?;
        transaction.commit()?;
        tracing::debug!(version = index + 1, "applied database migration");
    }
    Ok(())
}

fn version(conn: &Connection) -> Result<i64, DbError> {
    Ok(conn.query_row("PRAGMA user_version", [], |row| row.get(0))?)
}

use std::str::FromStr;

use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
    Row, SqlitePool,
};

use crate::Sticker;

type DbResult<T> = Result<T, Box<dyn std::error::Error>>;

pub(crate) async fn create_sqlite_pool(database_url: &str) -> DbResult<SqlitePool> {
    let connection_options = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal);

    let sqlite_pool = SqlitePoolOptions::new()
        .connect_with(connection_options)
        .await?;

    Ok(sqlite_pool)
}

pub(crate) async fn migrate_database(pool: &SqlitePool) -> DbResult<()> {
    sqlx::migrate!("./db").run(pool).await?;
    Ok(())
}

pub(crate) async fn insert_sticker(pool: &SqlitePool, sticker: Sticker) -> DbResult<()> {
    let mut tx = pool.begin().await?;

    sqlx::query("INSERT INTO sticker (uuid, markdown, color, pos_x, pos_y, height, width) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(sticker.uuid)
        .bind(sticker.markdown)
        .bind(sticker.color)
        .bind(sticker.pos_x)
        .bind(sticker.pos_y)
        .bind(sticker.height)
        .bind(sticker.width)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(())
}

pub(crate) async fn update_sticker_markdown(
    pool: &SqlitePool,
    uuid: &str,
    markdown: &str,
) -> DbResult<()> {
    let mut tx = pool.begin().await?;

    sqlx::query("UPDATE sticker SET markdown=? WHERE uuid=?")
        .bind(markdown)
        .bind(uuid)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(())
}

pub(crate) async fn update_sticker_color(
    pool: &SqlitePool,
    uuid: &str,
    color: &str,
) -> DbResult<()> {
    let mut tx = pool.begin().await?;

    sqlx::query("UPDATE sticker SET color=? WHERE uuid=?")
        .bind(color)
        .bind(uuid)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(())
}

pub(crate) async fn update_sticker_position(
    pool: &SqlitePool,
    uuid: &str,
    pos_x: i32,
    pos_y: i32,
) -> DbResult<()> {
    let mut tx = pool.begin().await?;

    sqlx::query("UPDATE sticker SET pos_x=?, pos_y=? WHERE uuid=?")
        .bind(pos_x)
        .bind(pos_y)
        .bind(uuid)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(())
}

pub(crate) async fn update_sticker_size(
    pool: &SqlitePool,
    uuid: &str,
    width: u32,
    height: u32,
) -> DbResult<()> {
    let mut tx = pool.begin().await?;

    sqlx::query("UPDATE sticker SET height=?, width=? WHERE uuid=?")
        .bind(height)
        .bind(width)
        .bind(uuid)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(())
}

pub(crate) async fn toggle_sticker_pinned(pool: &SqlitePool, uuid: &str) -> DbResult<bool> {
    let rows = sqlx::query("UPDATE sticker SET pinned=(CASE WHEN pinned=1 THEN 0 ELSE 1 END) WHERE uuid=? RETURNING pinned")
        .bind(uuid)
        .fetch_all(pool)
        .await?;

    for row in rows {
        let pinned: i8 = row.try_get("pinned")?;
        return Ok(pinned != 0);
    }

    Ok(false)
}

pub(crate) async fn remove_sticker(pool: &SqlitePool, uuid: &str) -> DbResult<()> {
    let mut tx = pool.begin().await?;

    sqlx::query("UPDATE sticker SET archived=? WHERE uuid=?")
        .bind(1)
        .bind(uuid)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(())
}

pub(crate) async fn delete_stickers(pool: &SqlitePool, stickers: &Vec<Sticker>) -> DbResult<()> {
    let mut tx = pool.begin().await?;

    for sticker in stickers {
        sqlx::query("DELETE FROM sticker WHERE uuid=?")
            .bind(&sticker.uuid)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;

    Ok(())
}

pub(crate) async fn recover_stickers(pool: &SqlitePool, stickers: &Vec<Sticker>) -> DbResult<()> {
    let mut tx = pool.begin().await?;

    for sticker in stickers {
        sqlx::query("UPDATE sticker SET archived=? WHERE uuid=?")
            .bind(0)
            .bind(&sticker.uuid)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;

    Ok(())
}

pub(crate) async fn list_stickers(pool: &SqlitePool) -> DbResult<Vec<Sticker>> {
    let stickers = sqlx::query_as::<_, Sticker>(
        "SELECT * FROM sticker WHERE archived = 0 ORDER BY updated_at desc",
    )
    .fetch_all(pool)
    .await?;

    Ok(stickers)
}

pub(crate) async fn list_archived_stickers(pool: &SqlitePool) -> DbResult<Vec<Sticker>> {
    let stickers = sqlx::query_as::<_, Sticker>(
        "SELECT * FROM sticker WHERE archived = 1 ORDER BY updated_at desc",
    )
    .fetch_all(pool)
    .await?;

    Ok(stickers)
}

pub(crate) async fn get_sticker(pool: &SqlitePool, uuid: &str) -> DbResult<Sticker> {
    let sticker = sqlx::query_as::<_, Sticker>("SELECT * FROM sticker WHERE uuid = ?")
        .bind(uuid)
        .fetch_one(pool)
        .await?;

    Ok(sticker)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDb {
        dir: std::path::PathBuf,
    }

    impl TempDb {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("mdsticker-test-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&dir).unwrap();
            TempDb { dir }
        }

        fn url(&self) -> String {
            format!("sqlite:{}", self.dir.join("app.db").display())
        }
    }

    impl Drop for TempDb {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    async fn migrated_pool(db: &TempDb) -> SqlitePool {
        let pool = create_sqlite_pool(&db.url()).await.unwrap();
        migrate_database(&pool).await.unwrap();
        pool
    }

    #[tokio::test]
    async fn migration_is_idempotent_across_reopen() {
        let db = TempDb::new();
        migrated_pool(&db).await.close().await;
        // Reopening runs the migrator against the recorded checksum again.
        let pool = migrated_pool(&db).await;
        assert!(list_stickers(&pool).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn sticker_round_trip_through_repository() {
        let db = TempDb::new();
        let pool = migrated_pool(&db).await;

        insert_sticker(&pool, Sticker::new("a", -10, 20, 300, 400))
            .await
            .unwrap();
        insert_sticker(&pool, Sticker::new("b", 1, 2, 3, 4))
            .await
            .unwrap();

        update_sticker_markdown(&pool, "a", "# 見出し")
            .await
            .unwrap();
        update_sticker_color(&pool, "a", "#123456").await.unwrap();
        update_sticker_position(&pool, "a", 5, -6).await.unwrap();
        update_sticker_size(&pool, "a", 700, 800).await.unwrap();

        let a = get_sticker(&pool, "a").await.unwrap();
        assert_eq!(a.markdown, "# 見出し");
        assert_eq!(a.color, "#123456");
        assert_eq!((a.pos_x, a.pos_y), (5, -6));
        assert_eq!((a.width, a.height), (700, 800));
        assert!(!a.pinned);
        assert!(!a.created_at.is_empty());

        assert!(toggle_sticker_pinned(&pool, "a").await.unwrap());
        assert!(get_sticker(&pool, "a").await.unwrap().pinned);
        assert!(!toggle_sticker_pinned(&pool, "a").await.unwrap());
        assert!(!toggle_sticker_pinned(&pool, "missing").await.unwrap());

        remove_sticker(&pool, "a").await.unwrap();
        let active: Vec<_> = list_stickers(&pool).await.unwrap();
        assert_eq!(
            active.iter().map(|s| s.uuid.as_str()).collect::<Vec<_>>(),
            ["b"]
        );
        let archived = list_archived_stickers(&pool).await.unwrap();
        assert_eq!(
            archived.iter().map(|s| s.uuid.as_str()).collect::<Vec<_>>(),
            ["a"]
        );

        recover_stickers(&pool, &archived).await.unwrap();
        assert_eq!(list_stickers(&pool).await.unwrap().len(), 2);
        assert!(list_archived_stickers(&pool).await.unwrap().is_empty());

        delete_stickers(&pool, &archived).await.unwrap();
        let remaining = list_stickers(&pool).await.unwrap();
        assert_eq!(
            remaining
                .iter()
                .map(|s| s.uuid.as_str())
                .collect::<Vec<_>>(),
            ["b"]
        );
        assert!(get_sticker(&pool, "a").await.is_err());
    }
}

//! Adds clearly fake nurses to a development database. Safe to run again.

use std::error::Error;

use nursemate_api::{
    MIGRATOR,
    auth::hash_password,
    config::{Config, required},
};
use sqlx::PgPool;
use uuid::Uuid;

const NURSES: [(&str, &str, &str, &str); 3] = [
    (
        "Camille",
        "Démo",
        "+33199000001",
        "camille.demo@example.com",
    ),
    (
        "Sacha",
        "Exemple",
        "+33199000002",
        "sacha.exemple@example.com",
    ),
    ("Noa", "Fictif", "+33199000003", "noa.fictif@example.com"),
];
const GROUP_ID: Uuid = Uuid::from_u128(0xDE_0000_0001);

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    config.require_development("seed-demo")?;
    let password = required("DEMO_PASSWORD")?;
    if password.chars().count() < 12 {
        return Err("DEMO_PASSWORD must be 12 characters or more".into());
    }
    let hash = hash_password(&password)?;

    let pool = PgPool::connect(&config.database_url).await?;
    MIGRATOR.run(&pool).await?;
    let mut transaction = pool.begin().await?;
    sqlx::query(
        "INSERT INTO practice_groups (id, name) VALUES ($1, 'Cabinet Démo')
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(GROUP_ID)
    .execute(&mut *transaction)
    .await?;
    for (first_name, last_name, phone, email) in NURSES {
        let nurse_id: Uuid = sqlx::query_scalar(
            "INSERT INTO nurses (first_name, last_name, phone_number, email,
                                 street, postal_code, city, country)
             VALUES ($1, $2, $3, $4, '1 rue de l''Exemple', '00000', 'Ville-Démo', 'France')
             ON CONFLICT (email) DO UPDATE SET email = EXCLUDED.email
             RETURNING id",
        )
        .bind(first_name)
        .bind(last_name)
        .bind(phone)
        .bind(email)
        .fetch_one(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO demo_credentials (nurse_id, password_hash) VALUES ($1, $2)
             ON CONFLICT (nurse_id) DO UPDATE SET password_hash = EXCLUDED.password_hash",
        )
        .bind(nurse_id)
        .bind(&hash)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO group_members (group_id, nurse_id) VALUES ($1, $2)
             ON CONFLICT DO NOTHING",
        )
        .bind(GROUP_ID)
        .bind(nurse_id)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    println!("Seeded {} demo nurses", NURSES.len());
    Ok(())
}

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

    let pool = PgPool::connect_with(config.database).await?;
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
    sqlx::query(
        "INSERT INTO patients (id, group_id, first_name, last_name, birth_date, street,
                               postal_code, city, country, access_notes, created_by, updated_by)
         SELECT p.id, $1, p.first_name, p.last_name, p.birth_date, p.street,
                '00000', 'Ville-Démo', 'France', p.access_notes, n.id, n.id
         FROM nurses n, (VALUES
             ('00000000-0000-0000-0000-0000000000a1'::uuid, 'Patient', 'Fictif-Un',
              '1940-01-01'::date, '2 rue de l''Exemple', 'Code fictif 0000, 2e étage'),
             ('00000000-0000-0000-0000-0000000000a2'::uuid, 'Patiente', 'Fictive-Deux',
              '1952-02-02'::date, '3 rue de l''Exemple', NULL)
         ) AS p (id, first_name, last_name, birth_date, street, access_notes)
         WHERE n.email = $2
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(GROUP_ID)
    .bind(NURSES[0].3)
    .execute(&mut *transaction)
    .await?;
    // Treatments around today, so the calendars have something to show.
    sqlx::query(
        "INSERT INTO treatments (id, patient_id, type, action, duration_minutes, start_date,
                                 end_date, recurrence, created_by, updated_by)
         SELECT t.id, t.patient_id, t.type, t.action, t.minutes, current_date + t.first,
                current_date + t.last, t.recurrence::jsonb, n.id, n.id
         FROM nurses n, (VALUES
             ('00000000-0000-0000-0000-0000000000b1'::uuid,
              '00000000-0000-0000-0000-0000000000a1'::uuid, 'injection',
              'Injection sous-cutanée (traitement de démonstration)', 15, -3, 10,
              '{\"times\": [\"08:00\", \"19:00\"], \"every_days\": 1}'),
             ('00000000-0000-0000-0000-0000000000b2'::uuid,
              '00000000-0000-0000-0000-0000000000a2'::uuid, 'dressing',
              'Pansement simple (soin de démonstration)', 30, -2, 14,
              '{\"times\": [\"10:00\"], \"every_days\": 2}'),
             ('00000000-0000-0000-0000-0000000000b3'::uuid,
              '00000000-0000-0000-0000-0000000000a2'::uuid, 'medication',
              'Perfusion continue à domicile, surveillance (démonstration)', 60, 1, 3, NULL)
         ) AS t (id, patient_id, type, action, minutes, first, last, recurrence)
         WHERE n.email = $1
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(NURSES[0].3)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "INSERT INTO cares (treatment_id, patient_id, nurse_id, starts_at, ends_at,
                            created_by, updated_by)
         SELECT c.treatment_id, t.patient_id, n.id, c.starts_at, c.ends_at, n.id, n.id
         FROM (
             SELECT t.id AS treatment_id, s.starts_at,
                    s.starts_at + make_interval(mins => t.duration_minutes) AS ends_at,
                    (ARRAY[$1, $2])[1 + (row_number() OVER (ORDER BY s.starts_at))::int % 2]
                        AS email
             FROM treatments t,
                  LATERAL (SELECT ((day::date + time::time) AT TIME ZONE 'Europe/Paris') AS starts_at
                           FROM generate_series(t.start_date, t.end_date,
                                    make_interval(days => (t.recurrence ->> 'every_days')::int))
                                AS day,
                                jsonb_array_elements_text(t.recurrence -> 'times') AS time
                  ) s
             WHERE t.id IN ('00000000-0000-0000-0000-0000000000b1',
                            '00000000-0000-0000-0000-0000000000b2')
             UNION ALL
             -- One care that spans several days, to show its first and last day.
             SELECT t.id, (t.start_date + time '09:00') AT TIME ZONE 'Europe/Paris',
                    (t.end_date + time '18:00') AT TIME ZONE 'Europe/Paris', $1
             FROM treatments t WHERE t.id = '00000000-0000-0000-0000-0000000000b3'
         ) c
         JOIN treatments t ON t.id = c.treatment_id
         JOIN nurses n ON n.email = c.email
         WHERE NOT EXISTS (SELECT 1 FROM cares WHERE treatment_id = c.treatment_id)",
    )
    .bind(NURSES[0].3)
    .bind(NURSES[1].3)
    .execute(&mut *transaction)
    .await?;
    // A prescription for the injections. Its pages are photographed in the
    // app: the seed adds no photo.
    sqlx::query(
        "INSERT INTO prescriptions (id, patient_id, prescriber_name, prescribed_on,
                                    valid_until, notes, created_by)
         SELECT '00000000-0000-0000-0000-0000000000d1', '00000000-0000-0000-0000-0000000000a1',
                'Dr Exemple (médecin de démonstration)', current_date - 3, current_date + 27,
                'Ordonnance de démonstration.', id
         FROM nurses WHERE email = $1
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(NURSES[0].3)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "UPDATE treatments SET prescription_id = '00000000-0000-0000-0000-0000000000d1'
         WHERE id = '00000000-0000-0000-0000-0000000000b1' AND prescription_id IS NULL",
    )
    .execute(&mut *transaction)
    .await?;
    // Handover notes from Sacha, which Camille has not read yet.
    sqlx::query(
        "INSERT INTO handover_notes (id, patient_id, author_nurse_id, written_at, done,
                                     to_watch, priority)
         SELECT n.id_note, n.patient_id, a.id, now() - n.age, n.done, n.to_watch, n.priority
         FROM nurses a, (VALUES
             ('00000000-0000-0000-0000-0000000000c1'::uuid,
              '00000000-0000-0000-0000-0000000000a1'::uuid, interval '14 hours',
              'Injection faite. Patient fatigué mais bien orienté (note de démonstration).',
              'Vérifier le point d''injection ce matin.', 'important'),
             ('00000000-0000-0000-0000-0000000000c2'::uuid,
              '00000000-0000-0000-0000-0000000000a2'::uuid, interval '2 days',
              'Pansement refait, plaie propre (note de démonstration).', NULL, 'normal')
         ) AS n (id_note, patient_id, age, done, to_watch, priority)
         WHERE a.email = $1
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(NURSES[1].3)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "INSERT INTO handover_reads (note_id, nurse_id)
         SELECT h.id, h.author_nurse_id FROM handover_notes h
         WHERE h.id IN ('00000000-0000-0000-0000-0000000000c1',
                        '00000000-0000-0000-0000-0000000000c2')
         ON CONFLICT DO NOTHING",
    )
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    println!(
        "Seeded {} demo nurses, 2 demo patients, their treatments and handover notes",
        NURSES.len()
    );
    Ok(())
}

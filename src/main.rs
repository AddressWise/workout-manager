use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool, postgres::PgPoolOptions, types::Json as SqlJson};
use std::{env, net::SocketAddr, path::PathBuf};
use tower_http::{
    compression::CompressionLayer,
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use tracing::info;

const EXERCISE_IMAGE_BASE: &str =
    "https://raw.githubusercontent.com/yuhonas/free-exercise-db/main/exercises/";

#[derive(Clone)]
struct AppState {
    pool: PgPool,
}

#[derive(Debug)]
struct AppError {
    status: StatusCode,
    message: String,
}

impl AppError {
    fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let body = Json(serde_json::json!({
            "error": self.message,
        }));

        (self.status, body).into_response()
    }
}

impl From<anyhow::Error> for AppError {
    fn from(error: anyhow::Error) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: error.to_string(),
        }
    }
}

impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: error.to_string(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct SeedExercise {
    id: String,
    name: String,
    force: Option<String>,
    level: String,
    mechanic: Option<String>,
    equipment: Option<String>,
    #[serde(rename = "primaryMuscles")]
    primary_muscles: Vec<String>,
    #[serde(rename = "secondaryMuscles")]
    secondary_muscles: Vec<String>,
    instructions: Vec<String>,
    category: String,
    images: Vec<String>,
}

#[derive(Debug, Serialize)]
struct ExerciseSummary {
    id: String,
    name: String,
    level: String,
    category: String,
    equipment: Option<String>,
    primary_muscles: Vec<String>,
    short_description: Option<String>,
    image_url: Option<String>,
}

#[derive(Debug, FromRow)]
struct ExerciseRow {
    id: String,
    name: String,
    level: String,
    category: String,
    equipment: Option<String>,
    primary_muscles: SqlJson<Vec<String>>,
    instructions: SqlJson<Vec<String>>,
    image_paths: SqlJson<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct ExerciseQuery {
    q: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CreatePlanRequest {
    name: String,
    notes: Option<String>,
    days: Vec<CreateDayRequest>,
}

#[derive(Debug, Deserialize)]
struct CreateDayRequest {
    name: String,
    blocks: Vec<CreateBlockRequest>,
}

#[derive(Debug, Deserialize)]
struct CreateBlockRequest {
    #[serde(rename = "type")]
    block_type: String,
    exercises: Vec<CreateBlockExerciseRequest>,
}

#[derive(Debug, Deserialize)]
struct CreateBlockExerciseRequest {
    exercise_id: String,
    sets: i32,
    reps: String,
}

#[derive(Debug, Serialize)]
struct WorkoutPlanDetail {
    id: i64,
    name: String,
    notes: Option<String>,
    created_at: DateTime<Utc>,
    days: Vec<WorkoutDayDetail>,
}

#[derive(Debug, Serialize)]
struct WorkoutDayDetail {
    id: i64,
    name: String,
    day_order: i32,
    blocks: Vec<WorkoutBlockDetail>,
}

#[derive(Debug, Serialize)]
struct WorkoutBlockDetail {
    id: i64,
    #[serde(rename = "type")]
    block_type: String,
    block_order: i32,
    exercises: Vec<WorkoutBlockExerciseDetail>,
}

#[derive(Debug, Serialize)]
struct WorkoutBlockExerciseDetail {
    exercise_id: String,
    exercise_name: String,
    sets: i32,
    reps: String,
    equipment: Option<String>,
    category: String,
    primary_muscles: Vec<String>,
}

#[derive(Debug, FromRow)]
struct WorkoutPlanRow {
    id: i64,
    name: String,
    notes: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct WorkoutDayRow {
    id: i64,
    name: String,
    day_order: i32,
}

#[derive(Debug, FromRow)]
struct WorkoutBlockRow {
    id: i64,
    block_type: String,
    block_order: i32,
}

#[derive(Debug, FromRow)]
struct WorkoutBlockExerciseRow {
    exercise_id: String,
    exercise_name: String,
    sets: i32,
    reps: String,
    equipment: Option<String>,
    category: String,
    primary_muscles: SqlJson<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct StartWorkoutRequest {
    day_id: i64,
}

#[derive(Debug, FromRow)]
struct SessionSeedRow {
    block_order: i32,
    block_type: String,
    exercise_order: i32,
    exercise_id: String,
    exercise_name: String,
    sets: i32,
    reps: String,
}

#[derive(Debug, Serialize)]
struct WorkoutSessionDetail {
    id: i64,
    plan_id: i64,
    plan_name: String,
    day_id: i64,
    day_name: String,
    status: String,
    started_at: DateTime<Utc>,
    completed_at: Option<DateTime<Utc>>,
    blocks: Vec<WorkoutSessionBlock>,
}

#[derive(Debug, Serialize)]
struct WorkoutSessionBlock {
    #[serde(rename = "type")]
    block_type: String,
    block_order: i32,
    exercises: Vec<WorkoutSessionExercise>,
}

#[derive(Debug, Serialize)]
struct WorkoutSessionExercise {
    exercise_id: String,
    exercise_name: String,
    exercise_order: i32,
    sets: Vec<WorkoutSessionSet>,
}

#[derive(Debug, Serialize)]
struct WorkoutSessionSet {
    id: i64,
    set_order: i32,
    target_reps: String,
    completed: bool,
    weight_kg: Option<f64>,
    reps_done: Option<i32>,
}

#[derive(Debug, FromRow)]
struct WorkoutSessionMetaRow {
    id: i64,
    plan_id: i64,
    plan_name: String,
    day_id: i64,
    day_name: String,
    status: String,
    started_at: DateTime<Utc>,
    completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, FromRow)]
struct WorkoutSessionSetRow {
    id: i64,
    block_order: i32,
    block_type: String,
    exercise_order: i32,
    exercise_id: String,
    exercise_name: String,
    set_order: i32,
    target_reps: String,
    completed: bool,
    weight_kg: Option<f64>,
    reps_done: Option<i32>,
}

#[derive(Debug, Deserialize)]
struct UpdateSessionSetRequest {
    completed: bool,
    weight_kg: Option<f64>,
    reps_done: Option<i32>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "workout_manager=info,tower_http=info".into()),
        )
        .init();

    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres:postgres@127.0.0.1:5432/workout_manager".into());
    let static_dir = env::var("STATIC_DIR").unwrap_or_else(|_| "static".into());
    let port = env::var("PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(3000);

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await?;

    run_migrations(&pool).await?;
    seed_exercises(&pool).await?;

    let state = AppState { pool };
    let static_path = PathBuf::from(&static_dir);
    let index_file = static_path.join("index.html");

    let app = Router::new()
        .route("/api/exercises", get(list_exercises))
        .route("/api/plans", get(list_plans).post(create_plan))
        .route("/api/plans/{plan_id}", delete(delete_plan))
        .route("/api/plans/{plan_id}/start", post(start_workout))
        .route("/api/sessions/active", get(get_active_session))
        .route("/api/sessions/{session_id}", get(get_session))
        .route(
            "/api/sessions/{session_id}/sets/{set_id}",
            patch(update_session_set),
        )
        .route("/api/sessions/{session_id}/complete", post(complete_session))
        .with_state(state)
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .layer(CompressionLayer::new())
        .fallback_service(ServeDir::new(static_path).fallback(ServeFile::new(index_file)));

    let address = SocketAddr::from(([0, 0, 0, 0], port));
    info!("listening on http://{}", address);

    let listener = tokio::net::TcpListener::bind(address).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}

async fn run_migrations(pool: &PgPool) -> anyhow::Result<()> {
    let statements = [
        r#"
        CREATE TABLE IF NOT EXISTS exercises (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            force TEXT,
            level TEXT NOT NULL,
            mechanic TEXT,
            equipment TEXT,
            primary_muscles JSONB NOT NULL,
            secondary_muscles JSONB NOT NULL,
            instructions JSONB NOT NULL,
            category TEXT NOT NULL,
            image_paths JSONB NOT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS workout_plans (
            id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
            name TEXT NOT NULL,
            notes TEXT,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS workout_days (
            id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
            plan_id BIGINT NOT NULL REFERENCES workout_plans(id) ON DELETE CASCADE,
            name TEXT NOT NULL,
            day_order INTEGER NOT NULL
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS workout_blocks (
            id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
            day_id BIGINT NOT NULL REFERENCES workout_days(id) ON DELETE CASCADE,
            block_type TEXT NOT NULL CHECK (block_type IN ('normal', 'superset')),
            block_order INTEGER NOT NULL
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS workout_block_exercises (
            id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
            block_id BIGINT NOT NULL REFERENCES workout_blocks(id) ON DELETE CASCADE,
            exercise_id TEXT NOT NULL REFERENCES exercises(id),
            exercise_order INTEGER NOT NULL,
            sets INTEGER NOT NULL CHECK (sets > 0),
            reps TEXT NOT NULL
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS workout_sessions (
            id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
            plan_id BIGINT NOT NULL REFERENCES workout_plans(id) ON DELETE CASCADE,
            day_id BIGINT NOT NULL REFERENCES workout_days(id) ON DELETE CASCADE,
            status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'completed')),
            started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            completed_at TIMESTAMPTZ
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS workout_session_sets (
            id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
            session_id BIGINT NOT NULL REFERENCES workout_sessions(id) ON DELETE CASCADE,
            block_order INTEGER NOT NULL,
            block_type TEXT NOT NULL CHECK (block_type IN ('normal', 'superset')),
            exercise_order INTEGER NOT NULL,
            exercise_id TEXT NOT NULL REFERENCES exercises(id),
            exercise_name TEXT NOT NULL,
            set_order INTEGER NOT NULL,
            target_reps TEXT NOT NULL,
            completed BOOLEAN NOT NULL DEFAULT FALSE,
            weight_kg DOUBLE PRECISION,
            reps_done INTEGER,
            completed_at TIMESTAMPTZ
        )
        "#,
        "CREATE INDEX IF NOT EXISTS idx_exercises_name ON exercises (name)",
        "CREATE INDEX IF NOT EXISTS idx_workout_days_plan ON workout_days (plan_id, day_order)",
        "CREATE INDEX IF NOT EXISTS idx_workout_blocks_day ON workout_blocks (day_id, block_order)",
        "CREATE INDEX IF NOT EXISTS idx_workout_block_exercises_block ON workout_block_exercises (block_id, exercise_order)",
        "CREATE INDEX IF NOT EXISTS idx_workout_sessions_status ON workout_sessions (status, started_at DESC)",
        "CREATE INDEX IF NOT EXISTS idx_workout_session_sets_session ON workout_session_sets (session_id, block_order, exercise_order, set_order)",
    ];

    for statement in statements {
        sqlx::query(statement).execute(pool).await?;
    }

    Ok(())
}

async fn seed_exercises(pool: &PgPool) -> anyhow::Result<()> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM exercises")
        .fetch_one(pool)
        .await?;
    if count > 0 {
        return Ok(());
    }

    let exercises: Vec<SeedExercise> =
        serde_json::from_str(include_str!("../data/exercises.json"))?;
    let mut tx = pool.begin().await?;

    for exercise in exercises {
        sqlx::query(
            r#"
            INSERT INTO exercises (
                id,
                name,
                force,
                level,
                mechanic,
                equipment,
                primary_muscles,
                secondary_muscles,
                instructions,
                category,
                image_paths
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            "#,
        )
        .bind(exercise.id)
        .bind(exercise.name)
        .bind(exercise.force)
        .bind(exercise.level)
        .bind(exercise.mechanic)
        .bind(exercise.equipment)
        .bind(sqlx::types::Json(exercise.primary_muscles))
        .bind(sqlx::types::Json(exercise.secondary_muscles))
        .bind(sqlx::types::Json(exercise.instructions))
        .bind(exercise.category)
        .bind(sqlx::types::Json(exercise.images))
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    info!("seeded exercise database");
    Ok(())
}

async fn list_exercises(
    State(state): State<AppState>,
    Query(query): Query<ExerciseQuery>,
) -> Result<Json<Vec<ExerciseSummary>>, AppError> {
    let rows: Vec<ExerciseRow> =
        if let Some(term) = query.q.filter(|value| !value.trim().is_empty()) {
            let pattern = format!("%{}%", term.trim());
            sqlx::query_as(
                r#"
            SELECT id, name, level, category, equipment, primary_muscles, instructions, image_paths
            FROM exercises
            WHERE name ILIKE $1
               OR category ILIKE $1
               OR equipment ILIKE $1
               OR primary_muscles::text ILIKE $1
            ORDER BY name
            LIMIT 100
            "#,
            )
            .bind(pattern)
            .fetch_all(&state.pool)
            .await?
        } else {
            sqlx::query_as(
                r#"
            SELECT id, name, level, category, equipment, primary_muscles, instructions, image_paths
            FROM exercises
            ORDER BY name
            "#,
            )
            .fetch_all(&state.pool)
            .await?
        };

    let response = rows
        .into_iter()
        .map(|row| ExerciseSummary {
            id: row.id,
            name: row.name,
            level: row.level,
            category: row.category,
            equipment: row.equipment,
            primary_muscles: row.primary_muscles.0,
            short_description: row.instructions.0.first().cloned(),
            image_url: first_image_url(&row.image_paths.0),
        })
        .collect();

    Ok(Json(response))
}

async fn list_plans(
    State(state): State<AppState>,
) -> Result<Json<Vec<WorkoutPlanDetail>>, AppError> {
    let plan_rows: Vec<WorkoutPlanRow> = sqlx::query_as(
        r#"
        SELECT id, name, notes, created_at
        FROM workout_plans
        ORDER BY created_at DESC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let mut plans = Vec::with_capacity(plan_rows.len());

    for plan_row in plan_rows {
        let day_rows: Vec<WorkoutDayRow> = sqlx::query_as(
            r#"
            SELECT id, name, day_order
            FROM workout_days
            WHERE plan_id = $1
            ORDER BY day_order
            "#,
        )
        .bind(plan_row.id)
        .fetch_all(&state.pool)
        .await?;

        let mut days = Vec::with_capacity(day_rows.len());

        for day_row in day_rows {
            let block_rows: Vec<WorkoutBlockRow> = sqlx::query_as(
                r#"
                SELECT id, block_type, block_order
                FROM workout_blocks
                WHERE day_id = $1
                ORDER BY block_order
                "#,
            )
            .bind(day_row.id)
            .fetch_all(&state.pool)
            .await?;

            let mut blocks = Vec::with_capacity(block_rows.len());

            for block_row in block_rows {
                let exercise_rows: Vec<WorkoutBlockExerciseRow> = sqlx::query_as(
                    r#"
                    SELECT
                        wbe.exercise_id,
                        e.name AS exercise_name,
                        wbe.sets,
                        wbe.reps,
                        e.equipment,
                        e.category,
                        e.primary_muscles
                    FROM workout_block_exercises wbe
                    JOIN exercises e ON e.id = wbe.exercise_id
                    WHERE wbe.block_id = $1
                    ORDER BY wbe.exercise_order
                    "#,
                )
                .bind(block_row.id)
                .fetch_all(&state.pool)
                .await?;

                blocks.push(WorkoutBlockDetail {
                    id: block_row.id,
                    block_type: block_row.block_type,
                    block_order: block_row.block_order,
                    exercises: exercise_rows
                        .into_iter()
                        .map(|row| WorkoutBlockExerciseDetail {
                            exercise_id: row.exercise_id,
                            exercise_name: row.exercise_name,
                            sets: row.sets,
                            reps: row.reps,
                            equipment: row.equipment,
                            category: row.category,
                            primary_muscles: row.primary_muscles.0,
                        })
                        .collect(),
                });
            }

            days.push(WorkoutDayDetail {
                id: day_row.id,
                name: day_row.name,
                day_order: day_row.day_order,
                blocks,
            });
        }

        plans.push(WorkoutPlanDetail {
            id: plan_row.id,
            name: plan_row.name,
            notes: plan_row.notes,
            created_at: plan_row.created_at,
            days,
        });
    }

    Ok(Json(plans))
}

async fn create_plan(
    State(state): State<AppState>,
    Json(payload): Json<CreatePlanRequest>,
) -> Result<Json<WorkoutPlanDetail>, AppError> {
    validate_plan(&payload)?;

    let mut tx = state.pool.begin().await?;
    let plan_row: WorkoutPlanRow = sqlx::query_as(
        r#"
        INSERT INTO workout_plans (name, notes)
        VALUES ($1, $2)
        RETURNING id, name, notes, created_at
        "#,
    )
    .bind(payload.name.trim())
    .bind(
        payload
            .notes
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty()),
    )
    .fetch_one(&mut *tx)
    .await?;

    let mut days = Vec::with_capacity(payload.days.len());

    for (day_index, day) in payload.days.iter().enumerate() {
        let day_row: WorkoutDayRow = sqlx::query_as(
            r#"
            INSERT INTO workout_days (plan_id, name, day_order)
            VALUES ($1, $2, $3)
            RETURNING id, name, day_order
            "#,
        )
        .bind(plan_row.id)
        .bind(day.name.trim())
        .bind((day_index + 1) as i32)
        .fetch_one(&mut *tx)
        .await?;

        let mut blocks = Vec::with_capacity(day.blocks.len());

        for (block_index, block) in day.blocks.iter().enumerate() {
            let block_row: WorkoutBlockRow = sqlx::query_as(
                r#"
                INSERT INTO workout_blocks (day_id, block_type, block_order)
                VALUES ($1, $2, $3)
                RETURNING id, block_type, block_order
                "#,
            )
            .bind(day_row.id)
            .bind(block.block_type.as_str())
            .bind((block_index + 1) as i32)
            .fetch_one(&mut *tx)
            .await?;

            let mut exercises = Vec::with_capacity(block.exercises.len());

            for (exercise_index, exercise) in block.exercises.iter().enumerate() {
                sqlx::query(
                    r#"
                    INSERT INTO workout_block_exercises (block_id, exercise_id, exercise_order, sets, reps)
                    VALUES ($1, $2, $3, $4, $5)
                    "#,
                )
                .bind(block_row.id)
                .bind(exercise.exercise_id.as_str())
                .bind((exercise_index + 1) as i32)
                .bind(exercise.sets)
                .bind(exercise.reps.trim())
                .execute(&mut *tx)
                .await?;

                let exercise_row: WorkoutBlockExerciseRow = sqlx::query_as(
                    r#"
                    SELECT
                        e.id AS exercise_id,
                        e.name AS exercise_name,
                        $2::INTEGER AS sets,
                        $3::TEXT AS reps,
                        e.equipment,
                        e.category,
                        e.primary_muscles
                    FROM exercises e
                    WHERE e.id = $1
                    "#,
                )
                .bind(exercise.exercise_id.as_str())
                .bind(exercise.sets)
                .bind(exercise.reps.trim())
                .fetch_one(&mut *tx)
                .await?;

                exercises.push(WorkoutBlockExerciseDetail {
                    exercise_id: exercise_row.exercise_id,
                    exercise_name: exercise_row.exercise_name,
                    sets: exercise_row.sets,
                    reps: exercise_row.reps,
                    equipment: exercise_row.equipment,
                    category: exercise_row.category,
                    primary_muscles: exercise_row.primary_muscles.0,
                });
            }

            blocks.push(WorkoutBlockDetail {
                id: block_row.id,
                block_type: block_row.block_type,
                block_order: block_row.block_order,
                exercises,
            });
        }

        days.push(WorkoutDayDetail {
            id: day_row.id,
            name: day_row.name,
            day_order: day_row.day_order,
            blocks,
        });
    }

    tx.commit().await?;

    Ok(Json(WorkoutPlanDetail {
        id: plan_row.id,
        name: plan_row.name,
        notes: plan_row.notes,
        created_at: plan_row.created_at,
        days,
    }))
}

async fn delete_plan(
    State(state): State<AppState>,
    Path(plan_id): Path<i64>,
) -> Result<StatusCode, AppError> {
    let deleted = sqlx::query("DELETE FROM workout_plans WHERE id = $1")
        .bind(plan_id)
        .execute(&state.pool)
        .await?
        .rows_affected();

    if deleted == 0 {
        return Err(AppError::not_found("Workout plan not found"));
    }

    Ok(StatusCode::NO_CONTENT)
}

async fn start_workout(
    State(state): State<AppState>,
    Path(plan_id): Path<i64>,
    Json(payload): Json<StartWorkoutRequest>,
) -> Result<Json<WorkoutSessionDetail>, AppError> {
    let day_exists: Option<i64> =
        sqlx::query_scalar("SELECT id FROM workout_days WHERE id = $1 AND plan_id = $2")
            .bind(payload.day_id)
            .bind(plan_id)
            .fetch_optional(&state.pool)
            .await?;

    if day_exists.is_none() {
        return Err(AppError::bad_request(
            "Selected day does not belong to this plan",
        ));
    }

    let seed_rows: Vec<SessionSeedRow> = sqlx::query_as(
        r#"
        SELECT
            wb.block_order,
            wb.block_type,
            wbe.exercise_order,
            e.id AS exercise_id,
            e.name AS exercise_name,
            wbe.sets,
            wbe.reps
        FROM workout_blocks wb
        JOIN workout_block_exercises wbe ON wbe.block_id = wb.id
        JOIN exercises e ON e.id = wbe.exercise_id
        WHERE wb.day_id = $1
        ORDER BY wb.block_order, wbe.exercise_order
        "#,
    )
    .bind(payload.day_id)
    .fetch_all(&state.pool)
    .await?;

    if seed_rows.is_empty() {
        return Err(AppError::bad_request("Workout day has no exercises"));
    }

    let mut tx = state.pool.begin().await?;

    let session_id: i64 = sqlx::query_scalar(
        r#"
        INSERT INTO workout_sessions (plan_id, day_id)
        VALUES ($1, $2)
        RETURNING id
        "#,
    )
    .bind(plan_id)
    .bind(payload.day_id)
    .fetch_one(&mut *tx)
    .await?;

    for row in seed_rows {
        for set_order in 1..=row.sets {
            sqlx::query(
                r#"
                INSERT INTO workout_session_sets (
                    session_id,
                    block_order,
                    block_type,
                    exercise_order,
                    exercise_id,
                    exercise_name,
                    set_order,
                    target_reps
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                "#,
            )
            .bind(session_id)
            .bind(row.block_order)
            .bind(row.block_type.as_str())
            .bind(row.exercise_order)
            .bind(row.exercise_id.as_str())
            .bind(row.exercise_name.as_str())
            .bind(set_order)
            .bind(row.reps.as_str())
            .execute(&mut *tx)
            .await?;
        }
    }

    tx.commit().await?;

    Ok(Json(load_session_detail(&state.pool, session_id).await?))
}

async fn get_active_session(
    State(state): State<AppState>,
) -> Result<Json<Option<WorkoutSessionDetail>>, AppError> {
    let session_id = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT id
        FROM workout_sessions
        WHERE status = 'active'
        ORDER BY started_at DESC
        LIMIT 1
        "#,
    )
    .fetch_optional(&state.pool)
    .await?;

    let response = match session_id {
        Some(id) => Some(load_session_detail(&state.pool, id).await?),
        None => None,
    };

    Ok(Json(response))
}

async fn get_session(
    State(state): State<AppState>,
    Path(session_id): Path<i64>,
) -> Result<Json<WorkoutSessionDetail>, AppError> {
    Ok(Json(load_session_detail(&state.pool, session_id).await?))
}

async fn update_session_set(
    State(state): State<AppState>,
    Path((session_id, set_id)): Path<(i64, i64)>,
    Json(payload): Json<UpdateSessionSetRequest>,
) -> Result<Json<WorkoutSessionDetail>, AppError> {
    let updated = sqlx::query(
        r#"
        UPDATE workout_session_sets
        SET
            completed = $3,
            weight_kg = $4,
            reps_done = $5,
            completed_at = CASE WHEN $3 THEN COALESCE(completed_at, NOW()) ELSE NULL END
        WHERE session_id = $1 AND id = $2
        "#,
    )
    .bind(session_id)
    .bind(set_id)
    .bind(payload.completed)
    .bind(payload.weight_kg)
    .bind(payload.reps_done)
    .execute(&state.pool)
    .await?;

    if updated.rows_affected() == 0 {
        return Err(AppError::not_found("Workout set not found"));
    }

    Ok(Json(load_session_detail(&state.pool, session_id).await?))
}

async fn complete_session(
    State(state): State<AppState>,
    Path(session_id): Path<i64>,
) -> Result<Json<WorkoutSessionDetail>, AppError> {
    let updated = sqlx::query(
        r#"
        UPDATE workout_sessions
        SET status = 'completed', completed_at = NOW()
        WHERE id = $1
        "#,
    )
    .bind(session_id)
    .execute(&state.pool)
    .await?;

    if updated.rows_affected() == 0 {
        return Err(AppError::not_found("Workout session not found"));
    }

    Ok(Json(load_session_detail(&state.pool, session_id).await?))
}

async fn load_session_detail(
    pool: &PgPool,
    session_id: i64,
) -> Result<WorkoutSessionDetail, AppError> {
    let meta: Option<WorkoutSessionMetaRow> = sqlx::query_as(
        r#"
        SELECT
            ws.id,
            wp.id AS plan_id,
            wp.name AS plan_name,
            wd.id AS day_id,
            wd.name AS day_name,
            ws.status,
            ws.started_at,
            ws.completed_at
        FROM workout_sessions ws
        JOIN workout_plans wp ON wp.id = ws.plan_id
        JOIN workout_days wd ON wd.id = ws.day_id
        WHERE ws.id = $1
        "#,
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await?;

    let meta = meta.ok_or_else(|| AppError::not_found("Workout session not found"))?;

    let rows: Vec<WorkoutSessionSetRow> = sqlx::query_as(
        r#"
        SELECT
            id,
            block_order,
            block_type,
            exercise_order,
            exercise_id,
            exercise_name,
            set_order,
            target_reps,
            completed,
            weight_kg,
            reps_done
        FROM workout_session_sets
        WHERE session_id = $1
        ORDER BY block_order, exercise_order, set_order
        "#,
    )
    .bind(session_id)
    .fetch_all(pool)
    .await?;

    let mut blocks: Vec<WorkoutSessionBlock> = Vec::new();

    for row in rows {
        if blocks
            .last()
            .map(|block| block.block_order != row.block_order)
            .unwrap_or(true)
        {
            blocks.push(WorkoutSessionBlock {
                block_type: row.block_type.clone(),
                block_order: row.block_order,
                exercises: Vec::new(),
            });
        }

        let block = blocks.last_mut().expect("block should exist");

        if block
            .exercises
            .last()
            .map(|exercise| exercise.exercise_order != row.exercise_order)
            .unwrap_or(true)
        {
            block.exercises.push(WorkoutSessionExercise {
                exercise_id: row.exercise_id.clone(),
                exercise_name: row.exercise_name.clone(),
                exercise_order: row.exercise_order,
                sets: Vec::new(),
            });
        }

        let exercise = block.exercises.last_mut().expect("exercise should exist");
        exercise.sets.push(WorkoutSessionSet {
            id: row.id,
            set_order: row.set_order,
            target_reps: row.target_reps,
            completed: row.completed,
            weight_kg: row.weight_kg,
            reps_done: row.reps_done,
        });
    }

    Ok(WorkoutSessionDetail {
        id: meta.id,
        plan_id: meta.plan_id,
        plan_name: meta.plan_name,
        day_id: meta.day_id,
        day_name: meta.day_name,
        status: meta.status,
        started_at: meta.started_at,
        completed_at: meta.completed_at,
        blocks,
    })
}

fn validate_plan(payload: &CreatePlanRequest) -> Result<(), AppError> {
    if payload.name.trim().is_empty() {
        return Err(AppError::bad_request("Plan name is required"));
    }
    if payload.days.is_empty() {
        return Err(AppError::bad_request("Add at least one workout day"));
    }

    for day in &payload.days {
        if day.name.trim().is_empty() {
            return Err(AppError::bad_request("Each workout day needs a name"));
        }
        if day.blocks.is_empty() {
            return Err(AppError::bad_request(
                "Each workout day needs at least one exercise block",
            ));
        }

        for block in &day.blocks {
            match block.block_type.as_str() {
                "normal" => {
                    if block.exercises.len() != 1 {
                        return Err(AppError::bad_request(
                            "Normal blocks must contain exactly one exercise",
                        ));
                    }
                }
                "superset" => {
                    if block.exercises.len() != 2 {
                        return Err(AppError::bad_request(
                            "Supersets must contain exactly two exercises",
                        ));
                    }
                }
                _ => {
                    return Err(AppError::bad_request("Unsupported block type"));
                }
            }

            for exercise in &block.exercises {
                if exercise.exercise_id.trim().is_empty() {
                    return Err(AppError::bad_request("Select an exercise for every slot"));
                }
                if exercise.sets <= 0 || exercise.sets > 20 {
                    return Err(AppError::bad_request("Sets must be between 1 and 20"));
                }
                if exercise.reps.trim().is_empty() {
                    return Err(AppError::bad_request("Repetition target is required"));
                }
            }
        }
    }

    Ok(())
}

fn first_image_url(paths: &[String]) -> Option<String> {
    paths
        .first()
        .map(|path| format!("{EXERCISE_IMAGE_BASE}{path}"))
}

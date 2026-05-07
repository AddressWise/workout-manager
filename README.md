# Workout Manager

Minimal cross-device workout planner and tracker with:

- PostgreSQL-backed exercise catalog seeded from `yuhonas/free-exercise-db`
- Workout plans with named days
- Straight-set exercises and two-exercise supersets
- Session tracking with per-set completion, weight, and reps logging
- Installable PWA shell for Android, Windows, and Linux browsers

## Run locally

1. Start PostgreSQL.
2. Set `DATABASE_URL` if you are not using the default:

```bash
export DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432/workout_manager
```

3. Launch the app:

```bash
cargo run
```

The server listens on `http://127.0.0.1:3000`.

## Run with Podman

```bash
podman compose up --build
```

This starts:

- PostgreSQL on port `5432`
- The app on port `3000`

On first boot the server creates the schema and seeds exercises from [data/exercises.json](/home/peter/workout-manager/data/exercises.json).

## Notes

- The exercise dataset is vendored in this repository so the app does not need runtime network access to seed the database.
- Exercise images are referenced from the original upstream GitHub raw URLs.

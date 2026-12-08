// Ensures Cargo recompiles `worldos-db` whenever a new SQL migration is added to `migrations/`,
// so `sqlx::migrate!("../../migrations")` always embeds every migration file.
fn main() {
    println!("cargo:rerun-if-changed=../../migrations");
}

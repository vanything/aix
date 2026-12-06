fn main() -> anyhow::Result<()> {
    if aix_cli::sandbox_exec::run_from_env()? {
        return Ok(());
    }
    aix_cli::app::run()
}

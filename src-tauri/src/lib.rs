pub mod analysis;
pub mod energy;
pub mod health;
pub mod hwinfo;
pub mod monitor;
pub mod runtime;
pub mod sensors;
pub mod session;
pub mod settings;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // `--simulate-missing-temp` dipakai saat demo sidang untuk menunjukkan
    // perilaku "sensor tidak tersedia" (DESIGN.md §10 butir 5). `args_os`
    // dipakai supaya argumen non-Unicode tidak membuat aplikasi panic saat start.
    let simulate_missing_temp = std::env::args_os()
        .any(|arg| arg == std::ffi::OsStr::new("--simulate-missing-temp"));

    tauri::Builder::default()
        // Harus plugin pertama: instance kedua langsung menyerahkan argumen ke
        // instance yang sudah jalan lalu keluar.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            runtime::on_second_instance(app, &args);
        }))
        .setup(move |app| {
            runtime::init(&app.handle().clone(), simulate_missing_temp)?;
            Ok(())
        })
        .on_window_event(runtime::handle_window_event)
        .invoke_handler(tauri::generate_handler![
            runtime::get_snapshot,
            runtime::get_settings,
            runtime::save_settings,
            runtime::configure_tray,
            runtime::set_tray_tooltip,
            runtime::get_specs,
            runtime::get_storage_scan,
            runtime::get_battery_health,
            runtime::get_cache_report,
            runtime::open_cache_folder,
            runtime::run_speed_test,
            runtime::get_energy,
            runtime::get_analysis,
            runtime::ask_pc,
            runtime::list_sessions,
            runtime::get_session,
            runtime::delete_session,
            runtime::start_session,
            runtime::stop_session,
            runtime::get_helper_status,
            runtime::start_helper,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

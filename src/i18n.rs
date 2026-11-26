//! Translations: American English, Brazilian Portuguese and European Spanish.

use crate::battery::State;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Lang {
    #[default]
    EnUs,
    PtBr,
    EsEs,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::EnUs, Lang::PtBr, Lang::EsEs];

    /// Name shown in the language picker (always in its own language).
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::EnUs => "English (US)",
            Lang::PtBr => "Português (Brasil)",
            Lang::EsEs => "Español (España)",
        }
    }

    /// Accepts "pt-BR", "pt_BR.UTF-8", "es", "en-US", ...
    pub fn from_code(code: &str) -> Option<Lang> {
        let c = code.trim().to_ascii_lowercase();
        if c.starts_with("pt") {
            Some(Lang::PtBr)
        } else if c.starts_with("es") {
            Some(Lang::EsEs)
        } else if c.starts_with("en") {
            Some(Lang::EnUs)
        } else {
            None
        }
    }

    /// OS language, falling back to English.
    pub fn detect() -> Lang {
        sys_locale::get_locale()
            .and_then(|l| Lang::from_code(&l))
            .unwrap_or_default()
    }

    pub fn t(self) -> &'static Texts {
        match self {
            Lang::EnUs => &EN_US,
            Lang::PtBr => &PT_BR,
            Lang::EsEs => &ES_ES,
        }
    }

    pub fn state(self, s: State) -> &'static str {
        let t = self.t();
        match s {
            State::Charging => t.state_charging,
            State::Discharging => t.state_discharging,
            State::Full => t.state_full,
            State::Empty => t.state_empty,
            State::Unknown => t.state_unknown,
        }
    }

    /// Formats a number using the language's decimal separator.
    pub fn num(self, v: Option<f32>, decimals: usize, unit: &str) -> String {
        let Some(v) = v else { return self.t().na.to_owned() };
        let mut s = format!("{v:.decimals$}");
        if self != Lang::EnUs {
            s = s.replace('.', ",");
        }
        if unit.is_empty() {
            s
        } else if unit == "%" && self == Lang::EnUs {
            format!("{s}%")
        } else {
            format!("{s} {unit}")
        }
    }

    /// Local date and time, e.g. "2026-11-26 14:05".
    pub fn datetime(self, ts: i64) -> String {
        chrono::DateTime::from_timestamp(ts, 0)
            .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_else(|| self.t().na.to_owned())
    }

    /// Day and month in the language's order: "11/26" (en-US) or "26/11".
    pub fn day_month(self, ts: i64) -> String {
        let fmt = if self == Lang::EnUs { "%m/%d" } else { "%d/%m" };
        chrono::DateTime::from_timestamp(ts, 0)
            .map(|d| d.with_timezone(&chrono::Local).format(fmt).to_string())
            .unwrap_or_default()
    }

    /// "Today 14:05", "Yesterday 09:30" or the full date.
    pub fn relative_datetime(self, ts: i64) -> String {
        use chrono::{Duration, Local};
        let Some(d) = chrono::DateTime::from_timestamp(ts, 0).map(|d| d.with_timezone(&Local)) else {
            return self.t().na.to_owned();
        };
        let today = Local::now().date_naive();
        let time = d.format("%H:%M");
        if d.date_naive() == today {
            format!("{} {time}", self.t().today)
        } else if d.date_naive() == today - Duration::days(1) {
            format!("{} {time}", self.t().yesterday)
        } else {
            format!("{} {time}", self.day_month(ts))
        }
    }

    /// Local time of day, e.g. "14:05".
    pub fn clock(self, ts: i64) -> String {
        chrono::DateTime::from_timestamp(ts, 0)
            .map(|d| d.with_timezone(&chrono::Local).format("%H:%M").to_string())
            .unwrap_or_default()
    }

    pub fn duration(self, seconds: Option<f32>) -> String {
        let Some(s) = seconds else { return self.t().na.to_owned() };
        let min = (s / 60.0).round() as u64;
        match (min / 60, min % 60) {
            (0, m) => format!("{m} min"),
            (h, 0) => format!("{h} h"),
            (h, m) => format!("{h} h {m} min"),
        }
    }
}

/// Every piece of text in the UI/CLI. `{}` marks where a value goes.
pub struct Texts {
    pub app_title: &'static str,
    pub refresh: &'static str,
    pub copy_json: &'static str,
    pub copied: &'static str,
    pub read_error: &'static str,
    pub no_battery_title: &'static str,
    pub no_battery_body: &'static str,
    pub battery_n: &'static str, // "Battery {n}"
    pub charge: &'static str,
    pub health: &'static str,
    pub cycles: &'static str,
    pub cycles_maybe_unknown: &'static str,
    pub cycles_zero_note: &'static str,
    pub vendor_model: &'static str,
    pub capacity_now: &'static str,
    pub capacity_design: &'static str,
    pub energy_now: &'static str,
    pub power: &'static str,
    pub voltage: &'static str,
    pub temperature: &'static str,
    pub technology: &'static str,
    pub serial_number: &'static str,
    pub time_left: &'static str,
    pub time_to_full: &'static str,
    pub to_full: &'static str,   // "{t} to full"
    pub remaining: &'static str, // "{t} remaining"
    pub state: &'static str,
    pub state_charging: &'static str,
    pub state_discharging: &'static str,
    pub state_full: &'static str,
    pub state_empty: &'static str,
    pub state_unknown: &'static str,
    pub health_note: &'static str,
    pub na: &'static str,
    pub window_error: &'static str,
    pub window_error_hint: &'static str,
    pub json_error: &'static str,
    pub agent_already_running: &'static str,
    pub agent_started: &'static str,
    pub db_error: &'static str,
    pub history_title: &'static str,
    pub no_sessions: &'static str,
    pub agent_hint: &'static str,
    pub col_start: &'static str,
    pub col_duration: &'static str,
    pub col_kind: &'static str,
    pub col_charge: &'static str,
    pub col_energy: &'static str,
    pub col_avg_power: &'static str,
    pub col_rate: &'static str,
    pub kind_discharge: &'static str,
    pub kind_charge: &'static str,
    pub ongoing: &'static str,
    pub tab_now: &'static str,
    pub tab_history: &'static str,
    pub tab_sessions: &'static str,
    pub range_24h: &'static str,
    pub range_7d: &'static str,
    pub range_30d: &'static str,
    pub charge_chart: &'static str,
    pub on_battery_time: &'static str,
    pub energy_used: &'static str,
    pub avg_power: &'static str,
    pub peak_power: &'static str,
    pub average_short: &'static str,
    pub no_history: &'static str,
    pub recording_off: &'static str,
    pub start_recording: &'static str,
    pub recording_on: &'static str,
    pub recording_paused: &'static str,
    pub today: &'static str,
    pub yesterday: &'static str,
    pub draining_title: &'static str,
    pub cpu_title: &'static str,
    pub estimate_note: &'static str,
    pub ac_note: &'static str,
    pub display_system: &'static str,
    pub cpu_label: &'static str,
    pub top_last_sessions: &'static str,
    pub top_period: &'static str,
    pub top_short: &'static str,
    pub no_app_data: &'static str,
    pub tab_settings: &'static str,
    pub settings_recording: &'static str,
    pub recording_paused_tray: &'static str,
    pub autostart_label: &'static str,
    pub tray_label: &'static str,
    pub tray_note: &'static str,
    pub data_title: &'static str,
    pub interval_label: &'static str,
    pub raw_days_label: &'static str,
    pub keep_days_label: &'static str,
    pub days_unit: &'static str,
    pub data_folder: &'static str,
    pub open_folder: &'static str,
    pub tray_open: &'static str,
    pub tray_pause: &'static str,
    pub tray_resume: &'static str,
    pub tray_quit: &'static str,
}

pub static EN_US: Texts = Texts {
    app_title: "batkit",
    refresh: "⟳ Refresh",
    copy_json: "Copy JSON",
    copied: "✔ Copied",
    read_error: "Could not read the battery",
    no_battery_title: "No battery found",
    no_battery_body: "This computer doesn't seem to have a battery.",
    battery_n: "Battery {n}",
    charge: "charge",
    health: "Health",
    cycles: "Cycles",
    cycles_maybe_unknown: "(unknown?)",
    cycles_zero_note: "the driver reported 0 (may mean 'unknown')",
    vendor_model: "Vendor / model",
    capacity_now: "Current capacity",
    capacity_design: "Design capacity",
    energy_now: "Energy now",
    power: "Power",
    voltage: "Voltage",
    temperature: "Temperature",
    technology: "Technology",
    serial_number: "Serial number",
    time_left: "Time left",
    time_to_full: "Time to full",
    to_full: "{t} to full",
    remaining: "{t} remaining",
    state: "Status",
    state_charging: "Charging",
    state_discharging: "On battery",
    state_full: "Fully charged",
    state_empty: "Empty",
    state_unknown: "Plugged in / unknown",
    health_note: "Estimated health = current capacity ÷ design capacity. \
                  It may differ from the value your OS shows, which uses its own calculation.",
    na: "n/a",
    window_error: "Could not open the window",
    window_error_hint: "Use `batkit --cli` to see the information in the terminal.",
    json_error: "Could not generate JSON",
    agent_already_running: "The batkit agent is already running.",
    agent_started: "Recording to",
    db_error: "History database error",
    history_title: "Recent sessions",
    no_sessions: "No sessions recorded yet.",
    agent_hint: "Start recording with `batkit --agent`.",
    col_start: "Start",
    col_duration: "Duration",
    col_kind: "Type",
    col_charge: "Charge",
    col_energy: "Energy",
    col_avg_power: "Avg power",
    col_rate: "Rate",
    kind_discharge: "On battery",
    kind_charge: "Charging",
    ongoing: "ongoing",
    tab_now: "Now",
    tab_history: "History",
    tab_sessions: "Sessions",
    range_24h: "24 h",
    range_7d: "7 days",
    range_30d: "30 days",
    charge_chart: "Charge",
    on_battery_time: "On battery",
    energy_used: "Energy used",
    avg_power: "Average",
    peak_power: "Peak",
    average_short: "avg",
    no_history: "No history in this period yet.",
    recording_off: "History recording is off, so nothing is being collected.",
    start_recording: "Start recording",
    recording_on: "Recording",
    recording_paused: "Not recording",
    today: "Today",
    yesterday: "Yesterday",
    draining_title: "What's using power",
    cpu_title: "What's using the CPU",
    estimate_note: "Estimated from CPU time · {w} in total",
    ac_note: "Power estimates appear while on battery.",
    display_system: "Display & system",
    cpu_label: "CPU",
    top_last_sessions: "Top consumers in your last {n} sessions on battery",
    top_period: "Top consumers in this period",
    top_short: "Top",
    no_app_data: "No per-app data yet. It's recorded while on battery.",
    tab_settings: "Settings",
    settings_recording: "Recording",
    recording_paused_tray: "Paused",
    autostart_label: "Start recording when I log in",
    tray_label: "Show an icon in the system tray",
    tray_note: "Changes to the tray apply the next time recording starts. Not available on macOS yet.",
    data_title: "Data",
    interval_label: "Sample every",
    raw_days_label: "Keep full detail for",
    keep_days_label: "Keep history for",
    days_unit: "days",
    data_folder: "Data folder",
    open_folder: "Open folder",
    tray_open: "Open batkit",
    tray_pause: "Pause recording",
    tray_resume: "Resume recording",
    tray_quit: "Stop recording",
};

pub static PT_BR: Texts = Texts {
    app_title: "batkit",
    refresh: "⟳ Atualizar",
    copy_json: "Copiar JSON",
    copied: "✔ Copiado",
    read_error: "Não foi possível ler a bateria",
    no_battery_title: "Nenhuma bateria encontrada",
    no_battery_body: "Este computador parece não ter bateria.",
    battery_n: "Bateria {n}",
    charge: "carga",
    health: "Saúde",
    cycles: "Ciclos",
    cycles_maybe_unknown: "(desconhecido?)",
    cycles_zero_note: "o driver informou 0 (pode ser 'desconhecido')",
    vendor_model: "Fabricante / modelo",
    capacity_now: "Capacidade atual",
    capacity_design: "Capacidade de fábrica",
    energy_now: "Energia agora",
    power: "Potência",
    voltage: "Tensão",
    temperature: "Temperatura",
    technology: "Tecnologia",
    serial_number: "Nº de série",
    time_left: "Tempo restante",
    time_to_full: "Tempo p/ encher",
    to_full: "{t} para encher",
    remaining: "{t} restantes",
    state: "Status",
    state_charging: "Carregando",
    state_discharging: "Na bateria",
    state_full: "Carga completa",
    state_empty: "Vazia",
    state_unknown: "Conectado / desconhecido",
    health_note: "Saúde estimada = capacidade atual ÷ capacidade de fábrica. \
                  Pode diferir do valor mostrado pelo sistema, que usa cálculo próprio.",
    na: "n/d",
    window_error: "Não foi possível abrir a janela",
    window_error_hint: "Use `batkit --cli` para ver as informações no terminal.",
    json_error: "Não foi possível gerar o JSON",
    agent_already_running: "O agente do batkit já está rodando.",
    agent_started: "Gravando em",
    db_error: "Erro no banco de histórico",
    history_title: "Sessões recentes",
    no_sessions: "Nenhuma sessão gravada ainda.",
    agent_hint: "Comece a gravar com `batkit --agent`.",
    col_start: "Início",
    col_duration: "Duração",
    col_kind: "Tipo",
    col_charge: "Carga",
    col_energy: "Energia",
    col_avg_power: "Potência média",
    col_rate: "Ritmo",
    kind_discharge: "Na bateria",
    kind_charge: "Carregando",
    ongoing: "em andamento",
    tab_now: "Agora",
    tab_history: "Histórico",
    tab_sessions: "Sessões",
    range_24h: "24 h",
    range_7d: "7 dias",
    range_30d: "30 dias",
    charge_chart: "Carga",
    on_battery_time: "Na bateria",
    energy_used: "Energia gasta",
    avg_power: "Média",
    peak_power: "Pico",
    average_short: "média",
    no_history: "Ainda não há histórico neste período.",
    recording_off: "A gravação do histórico está desligada; nada está sendo coletado.",
    start_recording: "Começar a gravar",
    recording_on: "Gravando",
    recording_paused: "Sem gravar",
    today: "Hoje",
    yesterday: "Ontem",
    draining_title: "O que está consumindo",
    cpu_title: "O que está usando a CPU",
    estimate_note: "Estimado pelo tempo de CPU · {w} no total",
    ac_note: "As estimativas de consumo aparecem quando está na bateria.",
    display_system: "Tela e sistema",
    cpu_label: "CPU",
    top_last_sessions: "Quem mais gastou nas suas últimas {n} sessões na bateria",
    top_period: "Quem mais gastou neste período",
    top_short: "Top",
    no_app_data: "Ainda não há dados por app. Eles são gravados quando está na bateria.",
    tab_settings: "Configurações",
    settings_recording: "Gravação",
    recording_paused_tray: "Pausado",
    autostart_label: "Começar a gravar quando eu entrar no sistema",
    tray_label: "Mostrar um ícone na bandeja do sistema",
    tray_note: "Mudanças na bandeja valem na próxima vez que a gravação começar. Ainda não disponível no macOS.",
    data_title: "Dados",
    interval_label: "Medir a cada",
    raw_days_label: "Guardar detalhe total por",
    keep_days_label: "Guardar histórico por",
    days_unit: "dias",
    data_folder: "Pasta de dados",
    open_folder: "Abrir pasta",
    tray_open: "Abrir o batkit",
    tray_pause: "Pausar gravação",
    tray_resume: "Retomar gravação",
    tray_quit: "Parar de gravar",
};

pub static ES_ES: Texts = Texts {
    app_title: "batkit",
    refresh: "⟳ Actualizar",
    copy_json: "Copiar JSON",
    copied: "✔ Copiado",
    read_error: "No se ha podido leer la batería",
    no_battery_title: "No se ha encontrado ninguna batería",
    no_battery_body: "Parece que este ordenador no tiene batería.",
    battery_n: "Batería {n}",
    charge: "carga",
    health: "Salud",
    cycles: "Ciclos",
    cycles_maybe_unknown: "(¿desconocido?)",
    cycles_zero_note: "el controlador ha devuelto 0 (puede significar 'desconocido')",
    vendor_model: "Fabricante / modelo",
    capacity_now: "Capacidad actual",
    capacity_design: "Capacidad de fábrica",
    energy_now: "Energía actual",
    power: "Potencia",
    voltage: "Tensión",
    temperature: "Temperatura",
    technology: "Tecnología",
    serial_number: "N.º de serie",
    time_left: "Tiempo restante",
    time_to_full: "Tiempo hasta carga",
    to_full: "{t} para la carga completa",
    remaining: "quedan {t}",
    state: "Estado",
    state_charging: "Cargando",
    state_discharging: "Con batería",
    state_full: "Carga completa",
    state_empty: "Vacía",
    state_unknown: "Conectado / desconocido",
    health_note: "Salud estimada = capacidad actual ÷ capacidad de fábrica. \
                  Puede diferir del valor que muestra el sistema, que usa su propio cálculo.",
    na: "n/d",
    window_error: "No se ha podido abrir la ventana",
    window_error_hint: "Usa `batkit --cli` para ver la información en el terminal.",
    json_error: "No se ha podido generar el JSON",
    agent_already_running: "El agente de batkit ya se está ejecutando.",
    agent_started: "Grabando en",
    db_error: "Error en la base de datos del historial",
    history_title: "Sesiones recientes",
    no_sessions: "Aún no se ha grabado ninguna sesión.",
    agent_hint: "Empieza a grabar con `batkit --agent`.",
    col_start: "Inicio",
    col_duration: "Duración",
    col_kind: "Tipo",
    col_charge: "Carga",
    col_energy: "Energía",
    col_avg_power: "Potencia media",
    col_rate: "Ritmo",
    kind_discharge: "Con batería",
    kind_charge: "Cargando",
    ongoing: "en curso",
    tab_now: "Ahora",
    tab_history: "Historial",
    tab_sessions: "Sesiones",
    range_24h: "24 h",
    range_7d: "7 días",
    range_30d: "30 días",
    charge_chart: "Carga",
    on_battery_time: "Con batería",
    energy_used: "Energía usada",
    avg_power: "Media",
    peak_power: "Pico",
    average_short: "media",
    no_history: "Aún no hay historial en este periodo.",
    recording_off: "La grabación del historial está desactivada; no se está recogiendo nada.",
    start_recording: "Empezar a grabar",
    recording_on: "Grabando",
    recording_paused: "Sin grabar",
    today: "Hoy",
    yesterday: "Ayer",
    draining_title: "Qué está consumiendo",
    cpu_title: "Qué está usando la CPU",
    estimate_note: "Estimado a partir del tiempo de CPU · {w} en total",
    ac_note: "Las estimaciones de consumo aparecen cuando funciona con batería.",
    display_system: "Pantalla y sistema",
    cpu_label: "CPU",
    top_last_sessions: "Lo que más ha consumido en tus últimas {n} sesiones con batería",
    top_period: "Lo que más ha consumido en este periodo",
    top_short: "Top",
    no_app_data: "Aún no hay datos por aplicación. Se graban cuando funciona con batería.",
    tab_settings: "Ajustes",
    settings_recording: "Grabación",
    recording_paused_tray: "En pausa",
    autostart_label: "Empezar a grabar al iniciar sesión",
    tray_label: "Mostrar un icono en la bandeja del sistema",
    tray_note: "Los cambios en la bandeja se aplican la próxima vez que empiece la grabación. Aún no disponible en macOS.",
    data_title: "Datos",
    interval_label: "Medir cada",
    raw_days_label: "Guardar todo el detalle durante",
    keep_days_label: "Guardar el historial durante",
    days_unit: "días",
    data_folder: "Carpeta de datos",
    open_folder: "Abrir carpeta",
    tray_open: "Abrir batkit",
    tray_pause: "Pausar grabación",
    tray_resume: "Reanudar grabación",
    tray_quit: "Dejar de grabar",
};

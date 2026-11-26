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
    pub subtitle: &'static str, // "{os} · refreshes every {n}s"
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
}

pub static EN_US: Texts = Texts {
    app_title: "batkit",
    subtitle: "{os} · refreshes every {n}s",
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
};

pub static PT_BR: Texts = Texts {
    app_title: "batkit",
    subtitle: "{os} · atualiza a cada {n}s",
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
};

pub static ES_ES: Texts = Texts {
    app_title: "batkit",
    subtitle: "{os} · se actualiza cada {n} s",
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
};

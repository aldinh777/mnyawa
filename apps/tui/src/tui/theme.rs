use ratatui::style::Color::{self, Rgb};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

pub(super) struct Theme {
    pub name: &'static str,
    pub description: &'static str,
    pub background: Color,
    pub panel: Color,
    pub qr: (Color, Color),
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub highlight: Color,
    pub danger: Color,
    pub pending: Color,
    pub success: Color,
    pub failure: Color,
    pub selected_success: Color,
    pub selected_failure: Color,
}

const INK: Color = Rgb(23, 22, 25);
const EMBER: Color = Rgb(255, 88, 45);

pub(super) const THEMES: &[Theme] = &[
    Theme {
        name: "Ember",
        qr: (INK, Rgb(255, 213, 146)),
        description: "Mnyala classic",
        background: INK,
        panel: Rgb(48, 45, 50),
        text: Rgb(255, 245, 230),
        muted: Rgb(189, 181, 174),
        accent: EMBER,
        highlight: Rgb(255, 181, 41),
        danger: EMBER,
        pending: Rgb(255, 190, 48),
        success: Rgb(109, 224, 151),
        selected_success: Rgb(0, 69, 30),
        selected_failure: Rgb(120, 0, 17),
        failure: Rgb(255, 110, 116),
    },
    Theme {
        name: "Lagoon",
        qr: (Rgb(7, 17, 20), Rgb(151, 252, 228)),
        description: "Inspired by Hyperliquid",
        background: Rgb(7, 17, 20),
        panel: Rgb(17, 37, 41),
        text: Rgb(230, 249, 246),
        muted: Rgb(152, 186, 187),
        accent: Rgb(80, 210, 193),
        highlight: Rgb(151, 252, 228),
        danger: Rgb(255, 116, 133),
        pending: Rgb(255, 190, 48),
        success: Rgb(109, 224, 151),
        selected_success: Rgb(0, 69, 30),
        selected_failure: Rgb(120, 0, 17),
        failure: Rgb(255, 116, 133),
    },
    Theme {
        name: "Midnight",
        qr: (Rgb(17, 20, 39), Rgb(215, 195, 255)),
        description: "Lilac and ice blue",
        background: Rgb(17, 20, 39),
        panel: Rgb(35, 40, 67),
        text: Rgb(240, 241, 255),
        muted: Rgb(174, 182, 215),
        accent: Rgb(191, 155, 255),
        highlight: Rgb(133, 207, 255),
        danger: Rgb(255, 137, 165),
        pending: Rgb(255, 190, 48),
        success: Rgb(109, 224, 151),
        selected_success: Rgb(0, 69, 30),
        selected_failure: Rgb(120, 0, 17),
        failure: Rgb(255, 137, 165),
    },
    Theme {
        name: "Paper",
        qr: (Rgb(11, 88, 89), Rgb(255, 252, 245)),
        description: "Warm light",
        background: Rgb(255, 252, 245),
        panel: Rgb(242, 234, 221),
        text: INK,
        muted: Rgb(95, 84, 77),
        accent: Rgb(165, 53, 17),
        highlight: Rgb(11, 88, 89),
        danger: Rgb(164, 30, 49),
        pending: Rgb(154, 79, 0),
        success: Rgb(0, 111, 53),
        selected_success: Rgb(157, 255, 184),
        selected_failure: Rgb(255, 177, 177),
        failure: Rgb(164, 30, 49),
    },
];

pub(super) fn load(dir: &Path) -> usize {
    fs::read_to_string(dir.join("theme"))
        .ok()
        .and_then(|name| THEMES.iter().position(|theme| theme.name == name.trim()))
        .unwrap_or_default()
}

pub(super) fn save(dir: &Path, index: usize) -> io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    writeln!(file, "{}", THEMES[index].name)?;
    file.persist(dir.join("theme"))?;
    Ok(())
}

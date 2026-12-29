use ratatui::style::Color::{self, Rgb};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

pub(super) struct HoldingColors {
    pub staked: Color,
    pub token: Color,
    pub earn: Color,
    pub spot: Color,
    pub gain: Color,
    pub loss: Color,
}

pub(super) struct Theme {
    pub holdings: HoldingColors,
    pub selected_holdings: HoldingColors,
    pub name: &'static str,
    pub description: &'static str,
    pub background: Color,
    pub panel: Color,
    pub group_row: Color,
    pub group_header: Color,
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

impl Theme {
    pub fn holding_colors(&self, selected: bool) -> &HoldingColors {
        if selected {
            &self.selected_holdings
        } else {
            &self.holdings
        }
    }
}

const INK: Color = Rgb(23, 22, 25);
const EMBER: Color = Rgb(255, 88, 45);

pub(super) const THEMES: &[Theme] = &[
    Theme {
        name: "Ember",
        holdings: HoldingColors {
            staked: Rgb(255, 153, 102),
            token: Rgb(255, 211, 121),
            earn: Rgb(246, 166, 206),
            spot: Rgb(133, 219, 206),
            gain: Rgb(176, 230, 107),
            loss: Rgb(255, 129, 106),
        },
        selected_holdings: HoldingColors {
            staked: Rgb(115, 41, 0),
            token: Rgb(82, 60, 0),
            earn: Rgb(104, 21, 71),
            spot: Rgb(0, 64, 62),
            gain: Rgb(34, 77, 0),
            loss: Rgb(120, 27, 0),
        },
        qr: (INK, Rgb(255, 213, 146)),
        description: "Mnyala classic",
        background: INK,
        panel: Rgb(48, 45, 50),
        group_row: Rgb(62, 36, 24),
        group_header: Rgb(91, 53, 32),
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
        holdings: HoldingColors {
            staked: Rgb(100, 225, 188),
            token: Rgb(121, 202, 255),
            earn: Rgb(234, 211, 147),
            spot: Rgb(182, 175, 255),
            gain: Rgb(84, 239, 165),
            loss: Rgb(255, 104, 126),
        },
        selected_holdings: HoldingColors {
            staked: Rgb(0, 84, 68),
            token: Rgb(0, 70, 119),
            earn: Rgb(105, 70, 0),
            spot: Rgb(67, 50, 138),
            gain: Rgb(0, 88, 46),
            loss: Rgb(149, 16, 50),
        },
        qr: (Rgb(7, 17, 20), Rgb(151, 252, 228)),
        description: "Inspired by Hyperliquid",
        background: Rgb(7, 17, 20),
        panel: Rgb(17, 37, 41),
        group_row: Rgb(5, 49, 48),
        group_header: Rgb(12, 64, 64),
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
        holdings: HoldingColors {
            staked: Rgb(194, 155, 255),
            token: Rgb(134, 220, 255),
            earn: Rgb(253, 166, 223),
            spot: Rgb(150, 239, 218),
            gain: Rgb(137, 245, 186),
            loss: Rgb(255, 145, 181),
        },
        selected_holdings: HoldingColors {
            staked: Rgb(72, 36, 131),
            token: Rgb(0, 62, 104),
            earn: Rgb(114, 22, 84),
            spot: Rgb(0, 72, 64),
            gain: Rgb(0, 73, 48),
            loss: Rgb(128, 0, 56),
        },
        qr: (Rgb(17, 20, 39), Rgb(215, 195, 255)),
        description: "Lilac and ice blue",
        background: Rgb(17, 20, 39),
        panel: Rgb(35, 40, 67),
        group_row: Rgb(46, 32, 79),
        group_header: Rgb(66, 50, 105),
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
        holdings: HoldingColors {
            staked: Rgb(165, 53, 17),
            token: Rgb(11, 96, 97),
            earn: Rgb(129, 66, 117),
            spot: Rgb(52, 82, 155),
            gain: Rgb(38, 104, 43),
            loss: Rgb(174, 40, 51),
        },
        selected_holdings: HoldingColors {
            staked: Rgb(255, 207, 172),
            token: Rgb(161, 255, 231),
            earn: Rgb(255, 197, 241),
            spot: Rgb(197, 221, 255),
            gain: Rgb(186, 255, 148),
            loss: Rgb(255, 181, 174),
        },
        qr: (Rgb(11, 88, 89), Rgb(255, 252, 245)),
        description: "Warm light",
        background: Rgb(255, 252, 245),
        panel: Rgb(242, 234, 221),
        group_row: Rgb(218, 238, 235),
        group_header: Rgb(184, 217, 214),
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

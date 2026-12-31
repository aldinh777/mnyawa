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
    mode: Mode,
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

enum Mode {
    Dark,
    Light,
}

const fn rgb(hex: u32) -> Color {
    let [_, r, g, b] = hex.to_be_bytes();
    Rgb(r, g, b)
}

const fn holdings([staked, token, earn, spot, gain, loss]: [u32; 6]) -> HoldingColors {
    HoldingColors {
        staked: rgb(staked),
        token: rgb(token),
        earn: rgb(earn),
        spot: rgb(spot),
        gain: rgb(gain),
        loss: rgb(loss),
    }
}

const fn inspired(
    name: &'static str,
    description: &'static str,
    mode: Mode,
    [background, panel, group_row, group_header]: [u32; 4],
    [text, muted, accent, highlight]: [u32; 4],
    normal: [u32; 6],
    selected: [u32; 6],
) -> Theme {
    let background = rgb(background);
    let text = rgb(text);
    let (qr, pending, success, failure, selected_success, selected_failure) = match mode {
        Mode::Dark => (
            (background, text),
            0xffd374,
            0x8ee6ad,
            0xff8a91,
            0x003820,
            0x680016,
        ),
        Mode::Light => (
            (text, background),
            0x794000,
            0x096135,
            0xa01c38,
            0x98ffba,
            0xffacb9,
        ),
    };
    Theme {
        name,
        mode,
        description,
        background,
        text,
        qr,
        panel: rgb(panel),
        group_row: rgb(group_row),
        group_header: rgb(group_header),
        muted: rgb(muted),
        accent: rgb(accent),
        highlight: rgb(highlight),
        holdings: holdings(normal),
        selected_holdings: holdings(selected),
        danger: rgb(failure),
        pending: rgb(pending),
        success: rgb(success),
        failure: rgb(failure),
        selected_success: rgb(selected_success),
        selected_failure: rgb(selected_failure),
    }
}

pub(super) const PAIRS: &[[Theme; 2]] = &[
    [
        inspired(
            "Mnyala",
            "Orange, mango, banana",
            Mode::Dark,
            [0x160e0b, 0x251a16, 0x352621, 0x46332b],
            [0xfafafa, 0xc4c4c8, 0xff7829, 0xffb529],
            [0xff914d, 0xffe45c, 0xffc19b, 0xd3d5dc, 0x79e29a, 0xff8085],
            [0x752700, 0x493900, 0x622042, 0x303340, 0x00451e, 0x780011],
        ),
        inspired(
            "Mnyala",
            "Orange and banana gold",
            Mode::Light,
            [0xfffefa, 0xf3f2ef, 0xe6e5e2, 0xffed99],
            [0x160e0b, 0x565559, 0xb04000, 0x803000],
            [0xa33600, 0x635000, 0x81440b, 0x454755, 0x126034, 0xa41d31],
            [0xffb529, 0xffe45c, 0xffcba9, 0xf0f0f4, 0x9affba, 0xffb5ba],
        ),
    ],
    [
        inspired(
            "Monero",
            "Orange on graphite",
            Mode::Dark,
            [0x101010, 0x232323, 0x303030, 0x4c4c4c],
            [0xffffff, 0xd1d1d1, 0xf16822, 0xff964f],
            [0xff995b, 0xdcdcdc, 0xd5b2fa, 0x91d8f2, 0x67df9e, 0xff7578],
            [0x502000, 0x222222, 0x460e59, 0x03354a, 0x003c19, 0x710017],
        ),
        inspired(
            "Monero",
            "Rust on silver",
            Mode::Light,
            [0xffffff, 0xf2f2f2, 0xe3e3e3, 0xcacaca],
            [0x171717, 0x4c4c4c, 0xb54408, 0x4c4c4c],
            [0x953800, 0x333333, 0x633686, 0x035470, 0x006032, 0xa41925],
            [0xffbf90, 0xffffff, 0xeacaff, 0xaee9ff, 0x94ffbe, 0xffb8bb],
        ),
    ],
    [
        inspired(
            "Binance",
            "Gold on carbon",
            Mode::Dark,
            [0x0b0e11, 0x1e2329, 0x392f16, 0x504018],
            [0xf5f5f5, 0xc4c9d1, 0xf0b90b, 0xf0b90b],
            [0xf0b90b, 0xfce095, 0xb6a4ff, 0x66d7eb, 0x0ecb81, 0xff6478],
            [0x643100, 0x382600, 0x442076, 0x003f4d, 0x00472b, 0x750719],
        ),
        inspired(
            "Binance",
            "Bronze on ivory",
            Mode::Light,
            [0xfffbea, 0xfff2cb, 0xf9e6ae, 0xf4d474],
            [0x1e2329, 0x5b4e2d, 0x714e00, 0x352906],
            [0x785000, 0x66390a, 0x583294, 0x005265, 0x006943, 0xaa1636],
            [0xf0b90b, 0xffe59d, 0xcbadff, 0x72e4ff, 0x33d797, 0xff6579],
        ),
    ],
    [
        inspired(
            "OKX Wallet",
            "Electric lime on black",
            Mode::Dark,
            [0x000000, 0x141414, 0x232423, 0x393b38],
            [0xffffff, 0xbabdb8, 0xb9ff2b, 0xcdff65],
            [0xd4d4d4, 0xecffb2, 0xbcaeee, 0x9cd9e6, 0x00d675, 0xff6075],
            [0x384226, 0x101509, 0x584175, 0x205361, 0x006237, 0xab1435],
        ),
        inspired(
            "OKX Wallet",
            "Leaf green on white",
            Mode::Light,
            [0xffffff, 0xf6f7f4, 0xeaf0e1, 0xc3cbb8],
            [0x10110e, 0x50544b, 0x426900, 0x243b00],
            [0x383838, 0x314d00, 0x5c3579, 0x00515a, 0x006639, 0xb81835],
            [0xdedede, 0xecffb2, 0xd6caff, 0x9cdcfe, 0x48ef99, 0xff95a3],
        ),
    ],
    [
        inspired(
            "Jupiter",
            "Lime on slate",
            Mode::Dark,
            [0x090d10, 0x212a36, 0x22361e, 0x364922],
            [0xe2e8f0, 0xcad5e2, 0xc7f284, 0xc7f284],
            [0xc7f284, 0x7adbf8, 0xe1a7ff, 0xffba78, 0x3ce3ab, 0xff6297],
            [0x354a00, 0x034568, 0x5b1883, 0x693511, 0x00523b, 0x930e40],
        ),
        inspired(
            "Jupiter",
            "Olive on pale lime",
            Mode::Light,
            [0xfafdea, 0xedf6d7, 0xe0f0bb, 0xc7e99b],
            [0x1d2b15, 0x465633, 0x396000, 0x263d17],
            [0x385a01, 0x005976, 0x713b81, 0x7b3808, 0x006348, 0xa61548],
            [0xc7f284, 0x8edcff, 0xf6baff, 0xffc48d, 0x63edc2, 0xff80ae],
        ),
    ],
    [
        inspired(
            "Near",
            "Mint on ink",
            Mode::Dark,
            [0x101820, 0x222b36, 0x10352e, 0x124638],
            [0xffffff, 0xbccad5, 0x00ec97, 0x00ec97],
            [0x65fbaa, 0x84caff, 0xffbb95, 0xfee685, 0x31f49c, 0xff8195],
            [0x004235, 0x003664, 0x491660, 0x583600, 0x00461b, 0x75001e],
        ),
        inspired(
            "Near",
            "Ink on mint",
            Mode::Light,
            [0xfafffc, 0xeef3f6, 0xccffe1, 0x97edc3],
            [0x101820, 0x364153, 0x006347, 0x101820],
            [0x005944, 0x184489, 0x6b2b73, 0x654404, 0x00592a, 0x9e1b37],
            [0x00ec97, 0x84caff, 0xffad88, 0xffd236, 0x65fbaa, 0xff91a1],
        ),
    ],
    [
        inspired(
            "Hyperliquid",
            "Seafoam on deep teal",
            Mode::Dark,
            [0x04060c, 0x112022, 0x0a302b, 0x0f3933],
            [0xf5fefd, 0xa2c7bd, 0x50d2c1, 0x97fce4],
            [0x97fce4, 0x80caff, 0xf4d087, 0xc5b4ff, 0x3fd68b, 0xff5470],
            [0x00443d, 0x004677, 0x694600, 0x43328a, 0x005636, 0x94142f],
        ),
        inspired(
            "Hyperliquid",
            "Teal on sea glass",
            Mode::Light,
            [0xf5fefd, 0xe0f5f2, 0xc5ebe8, 0x9ddcd5],
            [0x0f3933, 0x31554f, 0x005d59, 0x0f3933],
            [0x005852, 0x124b7d, 0x664500, 0x58348e, 0x006b45, 0xb02145],
            [0x97fce4, 0x95cfff, 0xf6d080, 0xc8b4ff, 0x61f3a7, 0xff8297],
        ),
    ],
    [
        inspired(
            "Gem Wallet",
            "Ice blue on midnight",
            Mode::Dark,
            [0x101323, 0x202438, 0x1c2954, 0x2c4081],
            [0xf5f7ff, 0xc2c8e9, 0x799bff, 0xaec1ff],
            [0x87a8ff, 0x70dfef, 0xd2a0ff, 0xffc485, 0x6ee9a9, 0xff879e],
            [0x173478, 0x004247, 0x5d1b6a, 0x623206, 0x004627, 0x760125],
        ),
        inspired(
            "Gem Wallet",
            "Sapphire on snow",
            Mode::Light,
            [0xffffff, 0xeff2fc, 0xdfe8ff, 0xc2d2fe],
            [0x24262a, 0x454f66, 0x2d5be6, 0x1d40ad],
            [0x264eb6, 0x005b6d, 0x773488, 0x81430f, 0x006137, 0xa42138],
            [0xa9cfff, 0x91f5fe, 0xf1c6ff, 0xffdd9b, 0xa6ffca, 0xffc5cd],
        ),
    ],
    [
        inspired(
            "Meteor Wallet",
            "Periwinkle on indigo",
            Mode::Dark,
            [0x100d21, 0x1f1a39, 0x302659, 0x413288],
            [0xf9f8ff, 0xc9c4eb, 0x9985ff, 0xb6aaff],
            [0x96aeff, 0x75e4ff, 0xd9a0ff, 0xffce83, 0x63edbd, 0xff91ae],
            [0x241372, 0x003d5c, 0x53085f, 0x542809, 0x003c28, 0x710026],
        ),
        inspired(
            "Meteor Wallet",
            "Indigo on mist",
            Mode::Light,
            [0xfaf9ff, 0xefecff, 0xe0dbff, 0xcac0ff],
            [0x19113b, 0x504872, 0x411edf, 0x3216a8],
            [0x3427ae, 0x005975, 0x782899, 0x774309, 0x006341, 0xaa1541],
            [0xbccaff, 0x8af1ff, 0xeac0ff, 0xffdc95, 0x85ffca, 0xffb5ce],
        ),
    ],
    [
        inspired(
            "Phantom",
            "Lavender on plum",
            Mode::Dark,
            [0x16131f, 0x282432, 0x332947, 0x433465],
            [0xf5f2ff, 0xccbfea, 0xab9ff2, 0xcabbff],
            [0xffb794, 0xb4a3ff, 0xff9cd4, 0x81dfd5, 0x89efac, 0xff8f9e],
            [0x602a12, 0x3c226d, 0x73154c, 0x00443d, 0x00481f, 0x7a0018],
        ),
        inspired(
            "Phantom",
            "Violet on lilac",
            Mode::Light,
            [0xf5f2ff, 0xece6ff, 0xe4dcff, 0xcdc1f6],
            [0x291d44, 0x4c416a, 0x5337ac, 0x3c315b],
            [0x8c4315, 0x4e44ce, 0x8a2462, 0x00594e, 0x066332, 0xa32344],
            [0xffca8e, 0xcbc1ff, 0xffbae6, 0x92f6dd, 0x90fcb9, 0xffadc0],
        ),
    ],
    [
        inspired(
            "Uniswap",
            "Hot pink on graphite",
            Mode::Dark,
            [0x131215, 0x221f24, 0x382630, 0x56263f],
            [0xfff9fc, 0xd6c4ce, 0xff59a5, 0xff9cca],
            [0xd5aaff, 0xff8bbc, 0xffcb83, 0x96cbff, 0x5ce5ac, 0xff897d],
            [0x49156c, 0x720037, 0x572800, 0x00345e, 0x003d24, 0x700d00],
        ),
        inspired(
            "Uniswap",
            "Raspberry on blush",
            Mode::Light,
            [0xfffafd, 0xffeff6, 0xffdcec, 0xffbfdc],
            [0x27141f, 0x654959, 0xc60060, 0x930045],
            [0x6621a1, 0xae0053, 0x804005, 0x154f91, 0x00633e, 0xad2619],
            [0xe4c2ff, 0xffc4df, 0xffda96, 0xaddaff, 0x85ffc2, 0xffbfab],
        ),
    ],
];

pub(super) const THEMES: &[Theme] = PAIRS.as_flattened();

impl Theme {
    pub fn mode_name(&self) -> &'static str {
        match self.mode {
            Mode::Dark => "Dark",
            Mode::Light => "Light",
        }
    }
}

pub(super) fn load(dir: &Path) -> usize {
    let Ok(saved) = fs::read_to_string(dir.join("theme")) else {
        return 0;
    };
    let mut lines = saved.trim().lines();
    let Some(name) = lines.next() else { return 0 };
    let name = match name {
        "Ember" => "Mnyala",
        "OKX" => "OKX Wallet",
        "NEAR Protocol" | "near.com" => "Near",
        other => other,
    };
    // Name-only preferences predate paired themes. Keep their original brightness.
    let mode = lines.next().unwrap_or(match name {
        "Gem Wallet" => "Light",
        _ => "Dark",
    });
    THEMES
        .iter()
        .position(|t| t.name == name && t.mode_name() == mode)
        .unwrap_or_default()
}

pub(super) fn save(dir: &Path, index: usize) -> io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    let theme = &THEMES[index];
    writeln!(file, "{}\n{}", theme.name, theme.mode_name())?;
    file.persist(dir.join("theme"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Color) -> f64 {
        let Rgb(r, g, b) = color else {
            panic!("Expected RGB theme color");
        };
        let linear = |channel: u8| {
            let value = f64::from(channel) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    }

    #[test]
    fn gains_and_losses_stay_readable_on_every_portfolio_surface() {
        for theme in THEMES {
            let check = |colors: &HoldingColors, background| {
                assert_ne!(colors.gain, colors.loss);
                for foreground in [colors.gain, colors.loss] {
                    let a = luminance(foreground);
                    let b = luminance(background);
                    let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                    assert!(
                        ratio >= 4.5,
                        "{} {} {foreground:?} on {background:?} ({ratio:.2})",
                        theme.name,
                        theme.mode_name()
                    );
                }
            };
            for background in [theme.background, theme.panel, theme.group_row] {
                check(&theme.holdings, background);
            }
            check(&theme.selected_holdings, theme.highlight);
        }
    }
}

use ctdesign::{MATERIAL, MaterialThickness, Rgba};
use limitless::server::effects::limitless_effects_v1::limitless_visual_effect_v1::Material as Wire;

use crate::protocols::effects::Kind;

#[derive(Clone, Copy)]
pub struct Edge {
    pub near: f32,
    pub near_length: f32,
    pub far: f32,
    pub far_reach: f32,
}

#[derive(Clone, Copy)]
pub struct Material {
    pub blur: f32,
    pub saturation: f32,
    pub veil: Rgba,
    pub cap: f32,
    pub floor: f32,
    pub solid: Rgba,
    pub reduced: Rgba,
    pub edge: Option<Edge>,
    pub halvings: usize,
}

const HALVINGS: usize = 3;

pub const STRIP: Material = Material {
    blur: ctdesign::SPACES_STRIP_BLUR,
    saturation: ctdesign::SPACES_STRIP_SATURATION,
    veil: ctdesign::SPACES_STRIP_TINT,
    cap: ctdesign::SPACES_STRIP_CAP,
    floor: 0.0,
    solid: ctdesign::SPACES_STRIP_TINT,
    reduced: ctdesign::SPACES_STRIP_TINT,
    edge: None,
    halvings: HALVINGS,
};

const SIDEBAR: [Material; 2] = [
    Material {
        blur: ctdesign::MATERIAL_SIDEBAR_BLUR,
        saturation: ctdesign::MATERIAL_SIDEBAR_SATURATION_LIGHT,
        veil: ctdesign::MATERIAL_SIDEBAR_TINT_LIGHT,
        cap: ctdesign::MATERIAL_SIDEBAR_CAP_LIGHT,
        floor: 0.0,
        solid: ctdesign::MATERIAL_SIDEBAR_INACTIVE_LIGHT,
        reduced: ctdesign::SIDEBAR_LIGHT_OPAQUE,
        edge: Some(Edge {
            near: ctdesign::MATERIAL_SIDEBAR_EDGE_NEAR_LIGHT,
            near_length: ctdesign::MATERIAL_SIDEBAR_EDGE_NEAR_LENGTH_LIGHT,
            far: ctdesign::MATERIAL_SIDEBAR_EDGE_FAR_LIGHT,
            far_reach: ctdesign::MATERIAL_SIDEBAR_EDGE_FAR_REACH,
        }),
        halvings: HALVINGS,
    },
    Material {
        blur: ctdesign::MATERIAL_SIDEBAR_BLUR,
        saturation: ctdesign::MATERIAL_SIDEBAR_SATURATION_DARK,
        veil: ctdesign::MATERIAL_SIDEBAR_TINT_DARK,
        cap: 1.0,
        floor: ctdesign::MATERIAL_SIDEBAR_FLOOR_DARK,
        solid: ctdesign::MATERIAL_SIDEBAR_INACTIVE_DARK,
        reduced: ctdesign::SIDEBAR_DARK_OPAQUE,
        edge: Some(Edge {
            near: ctdesign::MATERIAL_SIDEBAR_EDGE_NEAR_DARK,
            near_length: ctdesign::MATERIAL_SIDEBAR_EDGE_NEAR_LENGTH_DARK,
            far: ctdesign::MATERIAL_SIDEBAR_EDGE_FAR_DARK,
            far_reach: ctdesign::MATERIAL_SIDEBAR_EDGE_FAR_REACH,
        }),
        halvings: HALVINGS,
    },
];

const fn veiled(
    veils: [Rgba; 2],
    solids: [Rgba; 2],
    reduced: [Rgba; 2],
    tier: MaterialThickness,
) -> [Material; 2] {
    [
        Material {
            blur: tier.blur,
            saturation: 1.0,
            veil: veils[0],
            cap: 1.0,
            floor: 0.0,
            solid: solids[0],
            reduced: reduced[0],
            edge: None,
            halvings: HALVINGS,
        },
        Material {
            blur: tier.blur,
            saturation: 1.0,
            veil: veils[1],
            cap: 1.0,
            floor: 0.0,
            solid: solids[1],
            reduced: reduced[1],
            edge: None,
            halvings: HALVINGS,
        },
    ]
}

const fn at(color: Rgba, tier: MaterialThickness) -> Rgba {
    Rgba {
        a: tier.opacity,
        ..color
    }
}

const MENU: [Material; 2] = veiled(
    [
        at(ctdesign::MENU_LIGHT.bg, MATERIAL.thick),
        at(ctdesign::MENU_DARK.bg, MATERIAL.thick),
    ],
    [
        ctdesign::MENU_LIGHT_OPAQUE.bg,
        ctdesign::MENU_DARK_OPAQUE.bg,
    ],
    [
        ctdesign::MENU_LIGHT_OPAQUE.bg,
        ctdesign::MENU_DARK_OPAQUE.bg,
    ],
    MATERIAL.thick,
);

const SHEET: [Material; 2] = veiled(
    [
        at(ctdesign::DIALOG_SOLID_LIGHT, MATERIAL.thick),
        at(ctdesign::DIALOG_SOLID_DARK, MATERIAL.thick),
    ],
    [ctdesign::DIALOG_SOLID_LIGHT, ctdesign::DIALOG_SOLID_DARK],
    [ctdesign::BG_WINDOW_LIGHT, ctdesign::BG_WINDOW_DARK],
    MATERIAL.thick,
);

const HUD_OPAQUE: Rgba = Rgba {
    a: 1.0,
    ..ctdesign::HUD_BACKGROUND
};

const HUD: [Material; 2] = veiled(
    [ctdesign::HUD_BACKGROUND, ctdesign::HUD_BACKGROUND],
    [ctdesign::HUD_BACKGROUND, ctdesign::HUD_BACKGROUND],
    [HUD_OPAQUE, HUD_OPAQUE],
    MATERIAL.regular,
);

const TOOL_TIP: [Material; 2] = veiled(
    [ctdesign::TOOLTIP.bg_light, ctdesign::TOOLTIP.bg_dark],
    [
        ctdesign::TOOLTIP.bg_contrast_light,
        ctdesign::TOOLTIP.bg_contrast_dark,
    ],
    [
        ctdesign::TOOLTIP.bg_contrast_light,
        ctdesign::TOOLTIP.bg_contrast_dark,
    ],
    MATERIAL.regular,
);

const GLASS: [Material; 2] = veiled(
    [
        ctdesign::TOOLGROUP_BG_LIGHT,
        at(ctdesign::TOOLGROUP_BG_DARK, MATERIAL.regular),
    ],
    [
        ctdesign::TOOLGROUP_BG_LIGHT_OPAQUE,
        ctdesign::TOOLGROUP_BG_DARK_OPAQUE,
    ],
    [
        ctdesign::TOOLGROUP_BG_LIGHT_OPAQUE,
        ctdesign::TOOLGROUP_BG_DARK_OPAQUE,
    ],
    MATERIAL.regular,
);

const fn pocket(scale: f32, offset: f32, reduced: Rgba) -> Material {
    let opacity = 1.0 - scale;
    let level = offset / opacity;
    Material {
        blur: ctdesign::SCROLL_POCKET_BLUR,
        saturation: 1.0,
        veil: Rgba {
            r: level,
            g: level,
            b: level,
            a: opacity,
        },
        cap: 1.0,
        floor: 0.0,
        solid: Rgba::TRANSPARENT,
        reduced,
        edge: None,
        halvings: 1,
    }
}

pub const POCKET: [Material; 2] = [
    pocket(
        ctdesign::SCROLL_POCKET_SCALE_LIGHT,
        ctdesign::SCROLL_POCKET_OFFSET_LIGHT,
        ctdesign::BG_WINDOW_LIGHT,
    ),
    pocket(
        ctdesign::SCROLL_POCKET_SCALE_DARK,
        ctdesign::SCROLL_POCKET_OFFSET_DARK,
        ctdesign::BG_WINDOW_DARK,
    ),
];

impl Material {
    pub const fn flat(&self, transparency_reduced: bool) -> Rgba {
        if transparency_reduced {
            self.reduced
        } else {
            self.solid
        }
    }
}

pub fn material(kind: Kind, dark: bool) -> Material {
    (match kind {
        Kind::Material(Wire::Menu | Wire::Popover) => MENU,
        Kind::Material(Wire::Sheet) => SHEET,
        Kind::Material(Wire::HudWindow) => HUD,
        Kind::Material(Wire::ToolTip) => TOOL_TIP,
        Kind::Material(_) => SIDEBAR,
        Kind::Glass => GLASS,
    })[usize::from(dark)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pocket_veil_maps_each_level_to_scale_times_level_plus_offset() {
        let tones = [
            (
                ctdesign::SCROLL_POCKET_SCALE_LIGHT,
                ctdesign::SCROLL_POCKET_OFFSET_LIGHT,
            ),
            (
                ctdesign::SCROLL_POCKET_SCALE_DARK,
                ctdesign::SCROLL_POCKET_OFFSET_DARK,
            ),
        ];
        for (material, (scale, offset)) in POCKET.iter().zip(tones) {
            let [veil, .., opacity] = material.veil.premultiplied();
            for level in [0.0, 0.3, 1.0] {
                assert!((veil + level * (1.0 - opacity) - (scale * level + offset)).abs() < 1e-6);
            }
        }
    }
}

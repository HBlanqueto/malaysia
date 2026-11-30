use ctdesign::Rgba;

#[derive(Clone, Copy)]
pub struct Material {
    pub blur: f32,
    pub saturation: f32,
    pub veil: Rgba,
    pub cap: f32,
    pub floor: f32,
    pub solid: Rgba,
}

pub const STRIP: Material = Material {
    blur: ctdesign::SPACES_STRIP_BLUR,
    saturation: ctdesign::SPACES_STRIP_SATURATION,
    veil: ctdesign::SPACES_STRIP_TINT,
    cap: ctdesign::SPACES_STRIP_CAP,
    floor: 0.0,
    solid: ctdesign::SPACES_STRIP_TINT,
};

pub const SIDEBAR: [Material; 2] = [
    Material {
        blur: ctdesign::MATERIAL_SIDEBAR_BLUR,
        saturation: ctdesign::MATERIAL_SIDEBAR_SATURATION_LIGHT,
        veil: ctdesign::MATERIAL_SIDEBAR_TINT_LIGHT,
        cap: ctdesign::MATERIAL_SIDEBAR_CAP_LIGHT,
        floor: 0.0,
        solid: ctdesign::MATERIAL_SIDEBAR_INACTIVE_LIGHT,
    },
    Material {
        blur: ctdesign::MATERIAL_SIDEBAR_BLUR,
        saturation: ctdesign::MATERIAL_SIDEBAR_SATURATION_DARK,
        veil: ctdesign::MATERIAL_SIDEBAR_TINT_DARK,
        cap: 1.0,
        floor: ctdesign::MATERIAL_SIDEBAR_FLOOR_DARK,
        solid: ctdesign::MATERIAL_SIDEBAR_INACTIVE_DARK,
    },
];

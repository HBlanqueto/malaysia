use ctdesign::Rgba;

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
    pub edge: Option<Edge>,
}

pub const STRIP: Material = Material {
    blur: ctdesign::SPACES_STRIP_BLUR,
    saturation: ctdesign::SPACES_STRIP_SATURATION,
    veil: ctdesign::SPACES_STRIP_TINT,
    cap: ctdesign::SPACES_STRIP_CAP,
    floor: 0.0,
    solid: ctdesign::SPACES_STRIP_TINT,
    edge: None,
};

pub const SIDEBAR: [Material; 2] = [
    Material {
        blur: ctdesign::MATERIAL_SIDEBAR_BLUR,
        saturation: ctdesign::MATERIAL_SIDEBAR_SATURATION_LIGHT,
        veil: ctdesign::MATERIAL_SIDEBAR_TINT_LIGHT,
        cap: ctdesign::MATERIAL_SIDEBAR_CAP_LIGHT,
        floor: 0.0,
        solid: ctdesign::MATERIAL_SIDEBAR_INACTIVE_LIGHT,
        edge: Some(Edge {
            near: ctdesign::MATERIAL_SIDEBAR_EDGE_NEAR_LIGHT,
            near_length: ctdesign::MATERIAL_SIDEBAR_EDGE_NEAR_LENGTH_LIGHT,
            far: ctdesign::MATERIAL_SIDEBAR_EDGE_FAR_LIGHT,
            far_reach: ctdesign::MATERIAL_SIDEBAR_EDGE_FAR_REACH,
        }),
    },
    Material {
        blur: ctdesign::MATERIAL_SIDEBAR_BLUR,
        saturation: ctdesign::MATERIAL_SIDEBAR_SATURATION_DARK,
        veil: ctdesign::MATERIAL_SIDEBAR_TINT_DARK,
        cap: 1.0,
        floor: ctdesign::MATERIAL_SIDEBAR_FLOOR_DARK,
        solid: ctdesign::MATERIAL_SIDEBAR_INACTIVE_DARK,
        edge: Some(Edge {
            near: ctdesign::MATERIAL_SIDEBAR_EDGE_NEAR_DARK,
            near_length: ctdesign::MATERIAL_SIDEBAR_EDGE_NEAR_LENGTH_DARK,
            far: ctdesign::MATERIAL_SIDEBAR_EDGE_FAR_DARK,
            far_reach: ctdesign::MATERIAL_SIDEBAR_EDGE_FAR_REACH,
        }),
    },
];

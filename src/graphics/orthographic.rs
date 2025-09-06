const IDENTITY: [[f32; 4]; 4] = [
[1.0, 0.0, 0.0, 0.0],
[0.0, 1.0, 0.0, 0.0],
[0.0, 0.0, 1.0, 0.0],
[0.0, 0.0, 0.0, 1.0],
];

pub struct Orthographic {
    pub aspect: f32, // x:y
}

impl Orthographic {
    pub fn build_view_affine_matrix(&self, size: winit::dpi::PhysicalSize<u32>) -> [[f32; 4]; 4] {
        let width = size.width as f32;
        let height = size.height as f32;
        let actual_aspect = width / height;
        let mut res = IDENTITY;
        if actual_aspect >= self.aspect {
            res[0][0] = self.aspect / actual_aspect;
            res[1][1] = 1.0;

        } else {
        }
        res
    }
}

#[repr(C)]
#[derive(Debug, Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct OrthographicUniform {
    pub view_aff: [[f32; 4]; 4],
}

impl OrthographicUniform {
    pub fn new() -> Self {
        Self {
            view_aff: IDENTITY,
        }
    }
}

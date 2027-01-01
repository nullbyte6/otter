//! Draws the rectangles of the backgrounds and the underlines.

use slint::wgpu_30::wgpu;

use crate::colors::Rgb;

/// Shader that paints each vertex with its color.
const SHADER: &str = "
struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
}

@vertex
fn vertex(@location(0) position: vec2<f32>, @location(1) color: vec3<f32>) -> Vertex {
    return Vertex(vec4<f32>(position, 0.0, 1.0), color);
}

@fragment
fn fragment(input: Vertex) -> @location(0) vec4<f32> {
    return vec4<f32>(input.color, 1.0);
}
";

/// Numbers that describe one vertex: position and color.
const VERTEX_NUMBERS: usize = 5;

/// A filled rectangle, in physical pixels.
pub struct Quad {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub color: Rgb,
}

/// Pipeline that fills rectangles.
pub struct Quads {
    pipeline: wgpu::RenderPipeline,
}

impl Quads {
    /// Builds the pipeline for textures of a format.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader: wgpu::ShaderModule =
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("quads"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
        let attributes: [wgpu::VertexAttribute; 2] =
            wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x3];
        let layout: wgpu::VertexBufferLayout<'_> = wgpu::VertexBufferLayout {
            array_stride: (VERTEX_NUMBERS * size_of::<f32>()) as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        };
        let pipeline: wgpu::RenderPipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("quads"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(layout)],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fragment"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            });
        Self { pipeline }
    }

    /// Uploads the rectangles of a picture, or nothing when there are none.
    pub fn upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        quads: &[Quad],
        width: u32,
        height: u32,
    ) -> Option<wgpu::Buffer> {
        if quads.is_empty() {
            return None;
        }
        let bytes: Vec<u8> = quads
            .iter()
            .flat_map(|quad: &Quad| vertices(quad, width as f32, height as f32))
            .flat_map(f32::to_le_bytes)
            .collect();
        let buffer: wgpu::Buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("quads"),
            size: bytes.len() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, &bytes);
        Some(buffer)
    }

    /// Draws uploaded rectangles.
    pub fn render(&self, pass: &mut wgpu::RenderPass<'_>, buffer: &wgpu::Buffer) {
        let vertex_size: u64 = (VERTEX_NUMBERS * size_of::<f32>()) as u64;
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.draw(0..(buffer.size() / vertex_size) as u32, 0..1);
    }
}

/// The two triangles of a rectangle, in the coordinates of the texture.
fn vertices(quad: &Quad, width: f32, height: f32) -> impl Iterator<Item = f32> {
    let left: f32 = quad.left / width * 2.0 - 1.0;
    let right: f32 = quad.right / width * 2.0 - 1.0;
    let top: f32 = 1.0 - quad.top / height * 2.0;
    let bottom: f32 = 1.0 - quad.bottom / height * 2.0;
    let color: [f32; 3] = quad.color.map(|channel: u8| f32::from(channel) / 255.0);
    [
        [left, top],
        [left, bottom],
        [right, top],
        [right, top],
        [left, bottom],
        [right, bottom],
    ]
    .into_iter()
    .flat_map(move |[x, y]: [f32; 2]| [x, y, color[0], color[1], color[2]])
}

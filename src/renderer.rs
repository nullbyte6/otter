//! Draws the text of the terminal into a texture that Slint shows.

use glyphon::{
    Attrs, Buffer, Cache, Color, ColorMode, Family, FontSystem, Metrics, Resolution, Shaping,
    SwashCache, TextArea, TextAtlas, TextBounds, TextRenderer, Viewport,
};
use slint::wgpu_30::wgpu;

/// Font of the terminal.
const FONT: &str = "Cascadia Mono";

/// Size of the font, in logical pixels.
const FONT_SIZE: f32 = 15.0;

/// Height of a line, in logical pixels.
const LINE_HEIGHT: f32 = 19.0;

/// Format of the texture, one of those that Slint imports.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Background color, as sRGB values since the texture stores them unconverted.
const BACKGROUND: wgpu::Color = wgpu::Color {
    r: 0.047,
    g: 0.047,
    b: 0.047,
    a: 1.0,
};

/// Failure while drawing.
type Failure = Box<dyn std::error::Error>;

/// Size of a cell of the grid, in logical pixels.
#[derive(Clone, Copy)]
pub struct CellSize {
    pub width: f32,
    pub height: f32,
}

/// Text renderer that shares the graphics device of Slint.
pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    font_system: FontSystem,
    swash_cache: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    text_renderer: TextRenderer,
    buffer: Buffer,
    cell: CellSize,
}

impl Renderer {
    /// Prepares the font and the pipeline.
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let mut font_system: FontSystem = FontSystem::new();
        let cache: Cache = Cache::new(&device);
        let viewport: Viewport = Viewport::new(&device, &cache);
        let mut atlas: TextAtlas =
            TextAtlas::with_color_mode(&device, &queue, &cache, FORMAT, ColorMode::Web);
        let text_renderer: TextRenderer =
            TextRenderer::new(&mut atlas, &device, wgpu::MultisampleState::default(), None);
        let mut buffer: Buffer =
            Buffer::new(&mut font_system, Metrics::new(FONT_SIZE, LINE_HEIGHT));
        let cell: CellSize = measure_cell(&mut font_system, &mut buffer);
        Self {
            device,
            queue,
            font_system,
            swash_cache: SwashCache::new(),
            viewport,
            atlas,
            text_renderer,
            buffer,
            cell,
        }
    }

    /// Size of a cell of the grid.
    pub fn cell(&self) -> CellSize {
        self.cell
    }

    /// Draws the lines into a new texture of the given size in physical pixels.
    pub fn draw(
        &mut self,
        lines: &[String],
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<slint::Image, Failure> {
        self.prepare(lines, width, height, scale)?;
        let texture: wgpu::Texture = self.create_texture(width, height);
        self.paint(&texture)?;
        self.atlas.trim();
        Ok(slint::Image::try_from(texture)?)
    }

    /// Shapes the text and uploads its glyphs.
    fn prepare(
        &mut self,
        lines: &[String],
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<(), Failure> {
        set_text(&mut self.font_system, &mut self.buffer, &lines.join("\n"));
        self.viewport
            .update(&self.queue, Resolution { width, height });
        let area: TextArea<'_> = TextArea {
            buffer: &self.buffer,
            left: 0.0,
            top: 0.0,
            scale,
            bounds: TextBounds {
                left: 0,
                top: 0,
                right: width as i32,
                bottom: height as i32,
            },
            default_color: Color::rgb(204, 204, 204),
            custom_glyphs: &[],
        };
        self.text_renderer.prepare(
            &self.device,
            &self.queue,
            &mut self.font_system,
            &mut self.atlas,
            &self.viewport,
            [area],
            &mut self.swash_cache,
        )?;
        Ok(())
    }

    /// Creates an empty texture that can be drawn on and shown.
    fn create_texture(&self, width: u32, height: u32) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("terminal"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    }

    /// Paints the background and the prepared text.
    fn paint(&self, texture: &wgpu::Texture) -> Result<(), Failure> {
        let view: wgpu::TextureView = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder: wgpu::CommandEncoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass: wgpu::RenderPass<'_> =
                encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(BACKGROUND),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
            self.text_renderer
                .render(&self.atlas, &self.viewport, &mut pass)?;
        }
        self.queue.submit(Some(encoder.finish()));
        Ok(())
    }
}

/// Replaces the text of the buffer, one line of the grid per line.
fn set_text(font_system: &mut FontSystem, buffer: &mut Buffer, text: &str) {
    let attributes: Attrs<'_> = Attrs::new().family(Family::Name(FONT));
    buffer.set_text(text, &attributes, Shaping::Advanced, None);
    buffer.shape_until_scroll(font_system, false);
}

/// Measures the advance of the font.
fn measure_cell(font_system: &mut FontSystem, buffer: &mut Buffer) -> CellSize {
    set_text(font_system, buffer, "MMMMMMMMMM");
    let width: f32 = buffer
        .layout_runs()
        .next()
        .map_or(FONT_SIZE * 0.6, |run: glyphon::LayoutRun<'_>| {
            run.line_w / 10.0
        });
    CellSize {
        width,
        height: LINE_HEIGHT,
    }
}

//! Draws the cells of the terminal into a texture that Slint shows.

use std::collections::HashMap;

use glyphon::cosmic_text::fontdb::{FaceInfo, Language};
use glyphon::{
    Attrs, Buffer, Cache, Color, ColorMode, Family, FontSystem, Metrics, Resolution, Shaping,
    Style, SwashCache, TextArea, TextAtlas, TextBounds, TextRenderer, Viewport, Weight,
};
use otter_core::{Position, Snapshot};
use slint::wgpu_30::wgpu;

use crate::colors;
use crate::layout::{self, CellSize, Glyphs, Piece};
use crate::quads::{Quad, Quads};

/// Fonts of the terminal, by preference. The first ones have the icons that prompts use.
const FONTS: [&str; 4] = [
    "JetBrainsMonoNL NFM",
    "JetBrainsMonoNL Nerd Font Mono",
    "CaskaydiaMono NFM",
    "Cascadia Mono",
];

/// Size of the font, in logical pixels.
const FONT_SIZE: f32 = 15.0;

/// Height of a line, in logical pixels.
const LINE_HEIGHT: f32 = 19.0;

/// Format of the texture, one of those that Slint imports.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Shaped texts kept before starting over.
const CACHE_LIMIT: usize = 8192;

/// Failure while drawing.
type Failure = Box<dyn std::error::Error>;

/// Text renderer that shares the graphics device of Slint.
pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    font_system: FontSystem,
    font: &'static str,
    swash_cache: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    text_renderer: TextRenderer,
    quads: Quads,
    shaped: HashMap<Glyphs, Buffer>,
    cell: CellSize,
}

impl Renderer {
    /// Prepares the font and the pipelines.
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let mut font_system: FontSystem = FontSystem::new();
        let cache: Cache = Cache::new(&device);
        let viewport: Viewport = Viewport::new(&device, &cache);
        let mut atlas: TextAtlas =
            TextAtlas::with_color_mode(&device, &queue, &cache, FORMAT, ColorMode::Web);
        let text_renderer: TextRenderer =
            TextRenderer::new(&mut atlas, &device, wgpu::MultisampleState::default(), None);
        let quads: Quads = Quads::new(&device, FORMAT);
        let font: &'static str = pick_font(&font_system);
        let cell: CellSize = measure_cell(&mut font_system, font);
        Self {
            device,
            queue,
            font_system,
            font,
            swash_cache: SwashCache::new(),
            viewport,
            atlas,
            text_renderer,
            quads,
            shaped: HashMap::new(),
            cell,
        }
    }

    /// Size of a cell of the grid, in logical pixels.
    pub fn cell(&self) -> CellSize {
        self.cell
    }

    /// Draws the lines and the selection into a new texture of the given size in physical
    /// pixels.
    pub fn draw(
        &mut self,
        snapshot: &Snapshot,
        marked: Option<(Position, Position)>,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<slint::Image, Failure> {
        let cell: CellSize = CellSize {
            width: self.cell.width * scale,
            height: self.cell.height * scale,
        };
        let pieces: Vec<Piece> = layout::pieces(&snapshot.lines);
        self.shape(&pieces);
        self.prepare(&pieces, cell, width, height, scale)?;
        let mut backgrounds: Vec<Quad> = layout::quads(&snapshot.lines, cell);
        if let Some(marked) = marked {
            backgrounds.extend(layout::selection_quads(snapshot, marked, cell));
        }
        let texture: wgpu::Texture = self.create_texture(width, height);
        self.paint(&texture, &backgrounds)?;
        self.atlas.trim();
        Ok(slint::Image::try_from(texture)?)
    }

    /// Shapes the texts that are not shaped yet.
    fn shape(&mut self, pieces: &[Piece]) {
        if self.shaped.len() > CACHE_LIMIT {
            self.shaped.clear();
        }
        for piece in pieces {
            if !self.shaped.contains_key(&piece.glyphs) {
                let buffer: Buffer = shape_text(&mut self.font_system, self.font, &piece.glyphs);
                self.shaped.insert(piece.glyphs.clone(), buffer);
            }
        }
    }

    /// Places the shaped texts and uploads their glyphs.
    fn prepare(
        &mut self,
        pieces: &[Piece],
        cell: CellSize,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<(), Failure> {
        self.viewport
            .update(&self.queue, Resolution { width, height });
        let areas: Vec<TextArea<'_>> = pieces
            .iter()
            .filter_map(|piece: &Piece| {
                let buffer: &Buffer = self.shaped.get(&piece.glyphs)?;
                Some(text_area(buffer, piece, cell, scale))
            })
            .collect();
        self.text_renderer.prepare(
            &self.device,
            &self.queue,
            &mut self.font_system,
            &mut self.atlas,
            &self.viewport,
            areas,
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

    /// Paints the background, its rectangles and the prepared text.
    fn paint(&self, texture: &wgpu::Texture, backgrounds: &[Quad]) -> Result<(), Failure> {
        let view: wgpu::TextureView = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let vertices: Option<wgpu::Buffer> = self.quads.upload(
            &self.device,
            &self.queue,
            backgrounds,
            texture.width(),
            texture.height(),
        );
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
                            load: wgpu::LoadOp::Clear(background()),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
            if let Some(vertices) = &vertices {
                self.quads.render(&mut pass, vertices);
            }
            self.text_renderer
                .render(&self.atlas, &self.viewport, &mut pass)?;
        }
        self.queue.submit(Some(encoder.finish()));
        Ok(())
    }
}

/// Color of the window as wgpu takes it.
fn background() -> wgpu::Color {
    let [r, g, b]: [f64; 3] = colors::BACKGROUND.map(|channel: u8| f64::from(channel) / 255.0);
    wgpu::Color { r, g, b, a: 1.0 }
}

/// Places a shaped text at its cell, cut at the columns that it owns.
fn text_area<'a>(buffer: &'a Buffer, piece: &Piece, cell: CellSize, scale: f32) -> TextArea<'a> {
    let left: f32 = piece.column as f32 * cell.width;
    let top: f32 = piece.row as f32 * cell.height;
    let [red, green, blue]: [u8; 3] = piece.color;
    TextArea {
        buffer,
        left,
        top,
        scale,
        bounds: TextBounds {
            left: left as i32,
            top: top as i32,
            right: (left + piece.columns as f32 * cell.width).ceil() as i32,
            bottom: (top + cell.height).ceil() as i32,
        },
        default_color: Color::rgb(red, green, blue),
        custom_glyphs: &[],
    }
}

/// The first of the preferred fonts that is installed, or else the last one.
fn pick_font(font_system: &FontSystem) -> &'static str {
    let installed = |name: &str| {
        font_system.db().faces().any(|face: &FaceInfo| {
            face.families
                .iter()
                .any(|(family, _): &(String, Language)| family == name)
        })
    };
    FONTS
        .into_iter()
        .find(|name: &&str| installed(name))
        .unwrap_or(FONTS[FONTS.len() - 1])
}

/// Shapes a text with the font of the terminal.
fn shape_text(font_system: &mut FontSystem, font: &str, glyphs: &Glyphs) -> Buffer {
    let mut attributes: Attrs<'_> = Attrs::new().family(Family::Name(font));
    if glyphs.bold {
        attributes = attributes.weight(Weight::BOLD);
    }
    if glyphs.italic {
        attributes = attributes.style(Style::Italic);
    }
    let mut buffer: Buffer = Buffer::new(font_system, Metrics::new(FONT_SIZE, LINE_HEIGHT));
    buffer.set_text(&glyphs.text, &attributes, Shaping::Advanced, None);
    buffer.shape_until_scroll(font_system, false);
    buffer
}

/// Measures the advance of the font.
fn measure_cell(font_system: &mut FontSystem, font: &str) -> CellSize {
    let sample: Glyphs = Glyphs {
        text: "MMMMMMMMMM".to_string(),
        bold: false,
        italic: false,
    };
    let width: f32 = shape_text(font_system, font, &sample)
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

//! Draws the cells of the terminal into a texture that Slint shows.

use std::collections::HashMap;

use glyphon::cosmic_text::fontdb::{FaceInfo, Language};
use glyphon::{
    Attrs, Buffer, Cache, Color, ColorMode, Family, FontSystem, Metrics, Resolution, Shaping,
    Style, SwashCache, TextArea, TextAtlas, TextBounds, TextRenderer, Viewport, Weight,
};
use otter_core::{Position, Snapshot};
use slint::wgpu_30::wgpu;

use crate::colors::{Rgb, Scheme};
use crate::fonts;
use crate::layout::{self, CellSize, Glyphs, Piece};
use crate::quads::{Quad, Quads};
use crate::settings::{Fonts, INTERFACE_FONTS, TERMINAL_FONTS};

/// Cells from one position to another and the color behind them.
pub type Highlight = ((Position, Position), Rgb);

/// Height of a line for each pixel of font size.
const LINE_RATIO: f32 = 1.27;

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
    font: String,
    font_size: f32,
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
        let font: String = TERMINAL_FONTS[0].to_string();
        let font_size: f32 = 15.0;
        let cell: CellSize = measure_cell(&mut font_system, &font, font_size);
        Self {
            device,
            queue,
            font_system,
            font,
            font_size,
            swash_cache: SwashCache::new(),
            viewport,
            atlas,
            text_renderer,
            quads,
            shaped: HashMap::new(),
            cell,
        }
    }

    /// The fonts of the terminal and of the interface that can be chosen: the installed
    /// ones of each list and then those of the fonts folder, of which the terminal only
    /// takes the monospaced ones.
    pub fn load_fonts(&mut self) -> Fonts {
        let mut terminal: Vec<String> = installed(&self.font_system, &TERMINAL_FONTS);
        let mut interface: Vec<String> = installed(&self.font_system, &INTERFACE_FONTS);
        for font in fonts::load(&mut self.font_system) {
            if font.monospaced && !terminal.contains(&font.name) {
                terminal.push(font.name.clone());
            }
            if !interface.contains(&font.name) {
                interface.push(font.name);
            }
        }
        Fonts {
            terminal,
            interface,
            themes: Vec::new(),
        }
    }

    /// Changes the font of the terminal and its size, in logical pixels.
    pub fn set_font(&mut self, font: &str, size: f32) {
        if font != self.font || size != self.font_size {
            self.font = font.to_string();
            self.font_size = size;
            self.shaped.clear();
            self.cell = measure_cell(&mut self.font_system, font, size);
        }
    }

    /// Size of a cell of the grid, in logical pixels.
    pub fn cell(&self) -> CellSize {
        self.cell
    }

    /// Draws the lines and the highlighted ranges into a new texture of the given size in physical
    /// pixels.
    pub fn draw(
        &mut self,
        snapshot: &Snapshot,
        highlights: &[Highlight],
        scheme: &Scheme,
        width: u32,
        height: u32,
        scale: f32,
    ) -> Result<slint::Image, Failure> {
        let cell: CellSize = CellSize {
            width: self.cell.width * scale,
            height: self.cell.height * scale,
        };
        let pieces: Vec<Piece> = layout::pieces(&snapshot.lines, scheme);
        self.shape(&pieces);
        self.prepare(&pieces, cell, width, height, scale)?;
        let mut backgrounds: Vec<Quad> = layout::quads(&snapshot.lines, cell, scheme);
        for (range, color) in highlights {
            backgrounds.extend(layout::range_quads(snapshot, *range, cell, *color));
        }
        let texture: wgpu::Texture = self.create_texture(width, height);
        self.paint(&texture, &backgrounds, scheme.background)?;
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
                let buffer: Buffer = shape_text(
                    &mut self.font_system,
                    &self.font,
                    self.font_size,
                    &piece.glyphs,
                );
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
    fn paint(
        &self,
        texture: &wgpu::Texture,
        backgrounds: &[Quad],
        background: Rgb,
    ) -> Result<(), Failure> {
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
                            load: wgpu::LoadOp::Clear(clear_color(background)),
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

/// A color as wgpu takes it to clear a texture.
fn clear_color(color: Rgb) -> wgpu::Color {
    let [r, g, b]: [f64; 3] = color.map(|channel: u8| f64::from(channel) / 255.0);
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

/// The fonts of a list that are installed, or the last one when none is.
fn installed(font_system: &FontSystem, candidates: &[&str]) -> Vec<String> {
    let is_installed = |name: &str| {
        font_system.db().faces().any(|face: &FaceInfo| {
            face.families
                .iter()
                .any(|(family, _): &(String, Language)| family == name)
        })
    };
    let mut found: Vec<String> = candidates
        .iter()
        .filter(|name: &&&str| is_installed(name))
        .map(|name: &&str| name.to_string())
        .collect();
    if found.is_empty() {
        found.extend(candidates.last().map(|name: &&str| name.to_string()));
    }
    found
}

/// Shapes a text with a font of the terminal.
fn shape_text(font_system: &mut FontSystem, font: &str, size: f32, glyphs: &Glyphs) -> Buffer {
    let mut attributes: Attrs<'_> = Attrs::new().family(Family::Name(font));
    if glyphs.bold {
        attributes = attributes.weight(Weight::BOLD);
    }
    if glyphs.italic {
        attributes = attributes.style(Style::Italic);
    }
    let metrics: Metrics = Metrics::new(size, line_height(size));
    let mut buffer: Buffer = Buffer::new(font_system, metrics);
    buffer.set_text(&glyphs.text, &attributes, Shaping::Advanced, None);
    buffer.shape_until_scroll(font_system, false);
    buffer
}

/// Height of a line for a font size, in whole pixels.
fn line_height(size: f32) -> f32 {
    (size * LINE_RATIO).round()
}

/// Measures the advance of a font.
fn measure_cell(font_system: &mut FontSystem, font: &str, size: f32) -> CellSize {
    let sample: Glyphs = Glyphs {
        text: "MMMMMMMMMM".to_string(),
        bold: false,
        italic: false,
    };
    let width: f32 = shape_text(font_system, font, size, &sample)
        .layout_runs()
        .next()
        .map_or(size * 0.6, |run: glyphon::LayoutRun<'_>| run.line_w / 10.0);
    CellSize {
        width,
        height: line_height(size),
    }
}

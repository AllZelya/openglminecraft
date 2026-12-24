//! Thin OpenGL helpers: shaders, vertex buffers, 2D batches and screenshots.

use crate::atlas;
use crate::blocks::BlockType;
use glam::{IVec3, Mat4, Vec2, Vec3, Vec4};
use glow::HasContext;
use std::path::Path;
use std::rc::Rc;

pub type Gl = Rc<glow::Context>;

pub struct Shader {
    gl: Gl,
    program: glow::Program,
}

impl Shader {
    pub fn new(gl: &Gl, name: &str, vertex: &str, fragment: &str) -> Result<Self, String> {
        unsafe {
            let program = gl.create_program()?;
            let mut stages = Vec::new();
            for (kind, source) in [(glow::VERTEX_SHADER, vertex), (glow::FRAGMENT_SHADER, fragment)] {
                let stage = gl.create_shader(kind)?;
                gl.shader_source(stage, source);
                gl.compile_shader(stage);
                if !gl.get_shader_compile_status(stage) {
                    return Err(format!("Shader compile error in {name}: {}", gl.get_shader_info_log(stage)));
                }
                gl.attach_shader(program, stage);
                stages.push(stage);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(format!("Shader link error in {name}: {}", gl.get_program_info_log(program)));
            }
            for stage in stages {
                gl.detach_shader(program, stage);
                gl.delete_shader(stage);
            }
            Ok(Self { gl: gl.clone(), program })
        }
    }

    pub fn bind(&self) {
        unsafe { self.gl.use_program(Some(self.program)) }
    }

    fn location(&self, name: &str) -> Option<glow::UniformLocation> {
        unsafe { self.gl.get_uniform_location(self.program, name) }
    }

    pub fn set_f32(&self, name: &str, value: f32) {
        unsafe { self.gl.uniform_1_f32(self.location(name).as_ref(), value) }
    }

    pub fn set_vec3(&self, name: &str, v: Vec3) {
        unsafe { self.gl.uniform_3_f32(self.location(name).as_ref(), v.x, v.y, v.z) }
    }

    pub fn set_vec4(&self, name: &str, v: Vec4) {
        unsafe { self.gl.uniform_4_f32(self.location(name).as_ref(), v.x, v.y, v.z, v.w) }
    }

    pub fn set_mat4(&self, name: &str, m: &Mat4) {
        unsafe { self.gl.uniform_matrix_4_f32_slice(self.location(name).as_ref(), false, &m.to_cols_array()) }
    }
}

/// VAO + VBO of floats. `layout` lists the component count of each attribute.
pub struct Mesh {
    gl: Gl,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    floats_per_vertex: usize,
    count: i32,
}

impl Mesh {
    pub fn new(gl: &Gl, layout: &[i32]) -> Result<Self, String> {
        unsafe {
            let vao = gl.create_vertex_array()?;
            let vbo = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let floats: i32 = layout.iter().sum();
            let mut offset = 0;
            for (i, &size) in layout.iter().enumerate() {
                gl.vertex_attrib_pointer_f32(i as u32, size, glow::FLOAT, false, floats * 4, offset * 4);
                gl.enable_vertex_attrib_array(i as u32);
                offset += size;
            }
            gl.bind_vertex_array(None);
            Ok(Self { gl: gl.clone(), vao, vbo, floats_per_vertex: floats as usize, count: 0 })
        }
    }

    pub fn upload(&mut self, data: &[f32], usage: u32) {
        self.count = (data.len() / self.floats_per_vertex) as i32;
        unsafe {
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            self.gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(data), usage);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn draw(&self, mode: u32) {
        if self.count > 0 {
            unsafe {
                self.gl.bind_vertex_array(Some(self.vao));
                self.gl.draw_arrays(mode, 0, self.count);
            }
        }
    }
}

impl Drop for Mesh {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_buffer(self.vbo);
            self.gl.delete_vertex_array(self.vao);
        }
    }
}

/// Uploads the block atlas and leaves it bound to texture unit 0; the game uses no other texture.
pub fn create_atlas_texture(gl: &Gl) -> Result<(), String> {
    let size = atlas::SIZE_PX as i32;
    let pixels = atlas::generate();
    unsafe {
        let texture = gl.create_texture()?;
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA as i32,
            size,
            size,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(&pixels)),
        );
        // 16px tiles -> 4 mip levels keep every level aligned to tile borders (no bleeding)
        for (parameter, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::NEAREST_MIPMAP_LINEAR as i32),
            (glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32),
            (glow::TEXTURE_MAX_LEVEL, 4),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, value);
        }
        gl.generate_mipmap(glow::TEXTURE_2D);
    }
    Ok(())
}

/// Wireframe cube around the targeted block.
pub struct BlockHighlight {
    shader: Shader,
    mesh: Mesh,
}

impl BlockHighlight {
    pub fn new(gl: &Gl) -> Result<Self, String> {
        let shader = Shader::new(
            gl,
            "Line",
            include_str!("../../Shaders/Line.vert"),
            include_str!("../../Shaders/Line.frag"),
        )?;
        let corner = |i: usize| [i & 1, i >> 1 & 1, i >> 2 & 1].map(|b| if b == 1 { 1.002f32 } else { -0.002 });
        let mut data = Vec::new();
        for a in 0..8 {
            for bit in [1, 2, 4] {
                if a & bit == 0 {
                    data.extend(corner(a));
                    data.extend(corner(a | bit));
                }
            }
        }
        let mut mesh = Mesh::new(gl, &[3])?;
        mesh.upload(&data, glow::STATIC_DRAW);
        Ok(Self { shader, mesh })
    }

    pub fn draw(&self, block: IVec3, view_projection: &Mat4) {
        self.shader.bind();
        self.shader.set_mat4("uMvp", &(*view_projection * Mat4::from_translation(block.as_vec3())));
        self.shader.set_vec4("uColor", Vec4::new(0.0, 0.0, 0.0, 0.7));
        self.mesh.draw(glow::LINES);
    }
}

/// Batches 2D quads in pixel coordinates (origin at the top-left corner).
pub struct Ui {
    shader: Shader,
    mesh: Mesh,
    vertices: Vec<f32>,
}

impl Ui {
    pub fn new(gl: &Gl) -> Result<Self, String> {
        let shader =
            Shader::new(gl, "Ui", include_str!("../../Shaders/Ui.vert"), include_str!("../../Shaders/Ui.frag"))?;
        Ok(Self { shader, mesh: Mesh::new(gl, &[2, 2, 4])?, vertices: Vec::new() })
    }

    fn quad(&mut self, points: [Vec2; 4], uvs: [[f32; 2]; 4], color: Vec4) {
        for i in [0, 1, 2, 0, 2, 3] {
            self.vertices.extend(points[i].to_array());
            self.vertices.extend(uvs[i]);
            self.vertices.extend(color.to_array());
        }
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Vec4) {
        let points = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)].map(Vec2::from);
        self.quad(points, [atlas::uv(atlas::WHITE, 0.5, 0.5); 4], color);
    }

    /// hollow rectangle
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, color: Vec4) {
        self.rect(x, y, w, t, color);
        self.rect(x, y + h - t, w, t, color);
        self.rect(x, y + t, t, h - 2.0 * t, color);
        self.rect(x + w - t, y + t, t, h - 2.0 * t, color);
    }

    /// isometric block icon
    pub fn block_icon(&mut self, block: BlockType, centre: Vec2, radius: f32) {
        let tiles = block.tiles();
        let at = |x: f32, y: f32| centre + Vec2::new(x * radius * 0.866, y * radius);
        let (top, bottom) = (at(0.0, -1.0), at(0.0, 1.0));
        let (upper_left, lower_left) = (at(-1.0, -0.5), at(-1.0, 0.5));
        let (upper_right, lower_right) = (at(1.0, -0.5), at(1.0, 0.5));

        for (points, tile, shade) in [
            ([upper_left, top, upper_right, centre], tiles.top, 1.0),
            ([upper_left, centre, bottom, lower_left], tiles.side, 0.78),
            ([centre, upper_right, lower_right, bottom], tiles.side, 0.6),
        ] {
            let uvs = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(u, v)| atlas::uv(tile, u, v));
            self.quad(points, uvs, Vec3::splat(shade).extend(1.0));
        }
    }

    pub fn flush(&mut self, width: f32, height: f32) {
        self.shader.bind();
        self.shader.set_mat4("uProjection", &Mat4::orthographic_rh_gl(0.0, width, height, 0.0, -1.0, 1.0));
        self.mesh.upload(&self.vertices, glow::STREAM_DRAW);
        self.mesh.draw(glow::TRIANGLES);
        self.vertices.clear();
    }
}

pub fn save_screenshot(gl: &Gl, width: u32, height: u32, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let stride = width as usize * 4;
    let mut pixels = vec![0u8; stride * height as usize];
    unsafe {
        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
        gl.read_pixels(
            0,
            0,
            width as i32,
            height as i32,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelPackData::Slice(Some(&mut pixels)),
        );
    }
    // OpenGL rows go bottom-up, PNG rows top-down
    let mut image: Vec<u8> = pixels.chunks_exact(stride).rev().flatten().copied().collect();
    image.iter_mut().skip(3).step_by(4).for_each(|alpha| *alpha = 255);

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path)?), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&image)?;
    println!("Screenshot saved: {}", path.display());
    Ok(())
}

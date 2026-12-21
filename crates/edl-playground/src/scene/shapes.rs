//! Small mesh builders.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// A convex polygon, triangulated as a fan.
pub fn polygon(points: &[Vec2]) -> Mesh {
    let positions: Vec<[f32; 3]> = points.iter().map(|p| [p.x, p.y, 0.0]).collect();
    let indices = (1..points.len() as u32 - 1).flat_map(|i| [0, i, i + 1]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_indices(Indices::U32(indices))
}

/// A dome: the upper half of an ellipse with its flat side on y = 0.
pub fn dome(width: f32, height: f32, segments: u32) -> Mesh {
    let points: Vec<Vec2> = (0..=segments)
        .map(|i| {
            let a = std::f32::consts::PI * i as f32 / segments as f32;
            Vec2::new(0.5 * width * a.cos(), height * a.sin())
        })
        .collect();
    polygon(&points)
}

/// A grid of vertices, `columns` wide and `rows` tall, joined into triangles.
/// Used for bands that follow the planet's curve.
pub struct Band {
    pub positions: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
}

impl Band {
    pub fn with_capacity(vertices: usize) -> Self {
        Self { positions: Vec::with_capacity(vertices), colors: Vec::with_capacity(vertices) }
    }

    pub fn push(&mut self, pos: Vec2, color: LinearRgba) {
        self.positions.push([pos.x, pos.y, 0.0]);
        self.colors.push(color.to_f32_array());
    }

    /// Write the band into `mesh`. Vertices must have been pushed row by row.
    pub fn write_to(self, mesh: &mut Mesh, columns: u32, rows: u32) {
        let mut indices = Vec::with_capacity(((columns - 1) * (rows - 1) * 6) as usize);
        for row in 0..rows - 1 {
            for col in 0..columns - 1 {
                let a = row * columns + col;
                let b = a + columns;
                indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_indices(Indices::U32(indices));
    }
}

pub fn empty_mesh() -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
}

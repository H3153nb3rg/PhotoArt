// SPDX-License-Identifier: GPL-3.0-or-later
//! Klassische Kunstfilter (Render-Stufe 1). Jeder Filter nimmt ein Foto und
//! liefert die volle Stilvariante (100 % Stärke) in gleicher Größe.

pub mod comic;
pub mod ink;
pub mod kuwahara;
pub mod lines;
pub mod oil;
pub mod pencil;
pub mod watercolor;

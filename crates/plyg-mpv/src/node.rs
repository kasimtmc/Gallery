//! mpv's values (`mpv_node` and the observed properties) as Rust's.

use crate::ffi::{self, mpv_node};
use std::ffi::{CStr, c_void};

/// A structured value (a property like `track-list`).
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    None,
    Str(String),
    Flag(bool),
    Int(i64),
    Double(f64),
    Array(Vec<Node>),
    Map(Vec<(String, Node)>),
}

impl Node {
    /// A map's value of `key`.
    pub fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Node::Map(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        if let Node::Str(s) = self { Some(s) } else { None }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Node::Int(i) => Some(*i),
            Node::Double(d) => Some(*d as i64),
            _ => None,
        }
    }

    pub fn as_double(&self) -> Option<f64> {
        match self {
            Node::Double(d) => Some(*d),
            Node::Int(i) => Some(*i as f64),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        if let Node::Flag(b) = self { Some(*b) } else { None }
    }
}

/// An observed property's value.
#[derive(Clone, Debug, PartialEq)]
pub enum PropValue {
    /// Unavailable (no file, not known yet).
    None,
    Flag(bool),
    Int(i64),
    Double(f64),
    Str(String),
    Node(Node),
}

unsafe fn text(p: *const std::ffi::c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

/// # Safety
/// `node` is a valid mpv_node libmpv gave.
pub unsafe fn node_from(node: &mpv_node) -> Node {
    unsafe {
        match node.format {
            ffi::FORMAT_STRING => Node::Str(text(node.u.string)),
            ffi::FORMAT_FLAG => Node::Flag(node.u.flag != 0),
            ffi::FORMAT_INT64 => Node::Int(node.u.int64),
            ffi::FORMAT_DOUBLE => Node::Double(node.u.double_),
            ffi::FORMAT_NODE_ARRAY | ffi::FORMAT_NODE_MAP if !node.u.list.is_null() => {
                let list = &*node.u.list;
                if list.num <= 0 || list.values.is_null() {
                    return if node.format == ffi::FORMAT_NODE_ARRAY { Node::Array(Vec::new()) } else { Node::Map(Vec::new()) };
                }
                let values = std::slice::from_raw_parts(list.values, list.num.max(0) as usize);
                if node.format == ffi::FORMAT_NODE_ARRAY {
                    Node::Array(values.iter().map(|v| node_from(v)).collect())
                } else {
                    let keys = std::slice::from_raw_parts(list.keys, list.num.max(0) as usize);
                    Node::Map(keys.iter().zip(values).map(|(k, v)| (text(*k), node_from(v))).collect())
                }
            }
            _ => Node::None,
        }
    }
}

/// # Safety
/// `data` points at a value of `format`, as in an mpv_event_property.
pub unsafe fn prop_from(format: i32, data: *mut c_void) -> PropValue {
    if data.is_null() {
        return PropValue::None;
    }
    unsafe {
        match format {
            ffi::FORMAT_FLAG => PropValue::Flag(*(data as *const i32) != 0),
            ffi::FORMAT_INT64 => PropValue::Int(*(data as *const i64)),
            ffi::FORMAT_DOUBLE => PropValue::Double(*(data as *const f64)),
            ffi::FORMAT_STRING => PropValue::Str(text(*(data as *const *const std::ffi::c_char))),
            ffi::FORMAT_NODE => PropValue::Node(node_from(&*(data as *const mpv_node))),
            _ => PropValue::None,
        }
    }
}

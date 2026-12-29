use crate::error::ApiError;
use serde_json::Value;

/// Typed accessors over a JSON argument object.
pub struct Args(pub Value);
impl Args {
    pub fn s(&self, k: &str) -> Result<String, ApiError> {
        self.os(k).ok_or_else(|| ApiError::invalid(format!("missing argument '{k}'")))
    }
    pub fn os(&self, k: &str) -> Option<String> { self.0.get(k).and_then(|v| v.as_str()).map(String::from).filter(|s| !s.is_empty()) }
    pub fn b(&self, k: &str) -> bool { self.0.get(k).and_then(|v| v.as_bool()).unwrap_or(false) }
    pub fn u(&self, k: &str) -> Result<u64, ApiError> { self.0.get(k).and_then(|v| v.as_u64()).ok_or_else(|| ApiError::invalid(format!("missing numeric argument '{k}'"))) }
    pub fn ou(&self, k: &str) -> Option<u64> { self.0.get(k).and_then(|v| v.as_u64()) }
    pub fn strs(&self, k: &str) -> Vec<String> {
        self.0.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
    }
    pub fn pairs(&self, k: &str) -> Vec<(String, String)> {
        self.0.get(k).and_then(|v| v.as_object()).map(|m| m.iter().map(|(a, b)| (a.clone(), b.as_str().map(String::from).unwrap_or_else(|| b.to_string()))).collect()).unwrap_or_default()
    }
    pub fn usizes(&self, k: &str) -> Vec<usize> { self.0.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect()).unwrap_or_default() }
    pub fn raw(&self, k: &str) -> Option<&Value> { self.0.get(k) }
}

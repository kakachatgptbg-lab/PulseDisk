use std::path::PathBuf;

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct NodeId(pub usize);

#[derive(Debug, Clone)]
pub struct FileNode {
    pub name: Box<str>,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub size: u64,
    pub file_count: u64,
    pub modified_unix: i64,
    pub is_dir: bool,
    pub is_reparse_point: bool,
}

#[derive(Debug, Clone)]
pub struct LargestFileEntry {
    pub id: NodeId,
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub modified_unix: i64,
}

#[derive(Default, Debug, Clone)]
pub struct DiskArena {
    pub nodes: Vec<FileNode>,
    pub root: Option<NodeId>,
    pub root_path: PathBuf,
}

impl DiskArena {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_root_path(root_path: PathBuf) -> Self {
        Self {
            nodes: Vec::new(),
            root: None,
            root_path,
        }
    }

    pub fn add_node(&mut self, node: FileNode) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(node);
        id
    }

    /// Reconstructs the full filesystem path for any node by walking up parent links
    pub fn get_full_path(&self, id: NodeId) -> PathBuf {
        if let Some(root_id) = self.root {
            if id == root_id {
                return self.root_path.clone();
            }
        }

        let mut segments = Vec::new();
        let mut curr = Some(id);

        while let Some(node_id) = curr {
            if Some(node_id) == self.root {
                break;
            }
            segments.push(self.nodes[node_id.0].name.as_ref());
            curr = self.nodes[node_id.0].parent;
        }

        segments.reverse();

        let mut path = self.root_path.clone();
        for segment in segments {
            path.push(segment);
        }
        path
    }

    /// Instantly filters and ranks the top largest non-directory files
    pub fn top_largest_files(&self, limit: usize) -> Vec<LargestFileEntry> {
        let mut file_ids: Vec<NodeId> = (0..self.nodes.len())
            .map(NodeId)
            .filter(|&id| {
                let node = &self.nodes[id.0];
                !node.is_dir && !node.is_reparse_point && node.size > 0
            })
            .collect();

        file_ids.sort_by(|&a, &b| self.nodes[b.0].size.cmp(&self.nodes[a.0].size));

        file_ids
            .into_iter()
            .take(limit)
            .map(|id| {
                let node = &self.nodes[id.0];
                LargestFileEntry {
                    id,
                    name: node.name.to_string(),
                    path: self.get_full_path(id),
                    size: node.size,
                    modified_unix: node.modified_unix,
                }
            })
            .collect()
    }

    /// Collects candidate files above `min_size` bytes for duplicate scanning
    pub fn collect_files_above_size(&self, min_size: u64) -> Vec<(PathBuf, u64)> {
        (0..self.nodes.len())
            .map(NodeId)
            .filter(|&id| {
                let node = &self.nodes[id.0];
                !node.is_dir && !node.is_reparse_point && node.size >= min_size
            })
            .map(|id| (self.get_full_path(id), self.nodes[id.0].size))
            .collect()
    }
}

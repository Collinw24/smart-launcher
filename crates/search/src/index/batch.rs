//! Batch indexing utilities.
//!
//! Provides efficient bulk indexing operations with progress tracking.

use crate::error::Result;
use crate::schema::Document;
use crate::SearchEngine;
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

/// A task for the batch indexer.
#[derive(Debug)]
pub enum IndexTask {
    /// Index documents for a property
    Index {
        property_id: String,
        documents: Vec<Document>,
    },
    /// Delete a document
    Delete {
        property_id: String,
        document_id: String,
    },
    /// Clear all documents for a property
    Clear { property_id: String },
    /// Shutdown the indexer
    Shutdown,
}

/// Result of a batch indexing operation.
#[derive(Debug)]
pub struct IndexResult {
    pub property_id: String,
    pub documents_indexed: usize,
    pub success: bool,
    pub error: Option<String>,
}

/// Batch indexer for processing indexing tasks asynchronously.
///
/// Uses a channel-based design for non-blocking indexing operations.
pub struct BatchIndexer {
    engine: Arc<SearchEngine>,
    sender: mpsc::Sender<IndexTask>,
}

impl BatchIndexer {
    /// Create a new batch indexer with the given engine.
    ///
    /// Spawns a background task to process indexing operations.
    pub fn new(engine: Arc<SearchEngine>, buffer_size: usize) -> Self {
        let (sender, receiver) = mpsc::channel(buffer_size);

        let engine_clone = Arc::clone(&engine);
        tokio::spawn(async move {
            Self::process_tasks(engine_clone, receiver).await;
        });

        Self { engine, sender }
    }

    async fn process_tasks(engine: Arc<SearchEngine>, mut receiver: mpsc::Receiver<IndexTask>) {
        info!("Batch indexer started");

        while let Some(task) = receiver.recv().await {
            match task {
                IndexTask::Index {
                    property_id,
                    documents,
                } => {
                    let count = documents.len();
                    match engine.index_documents(&property_id, documents) {
                        Ok(_) => {
                            debug!(property_id, count, "Batch indexed documents");
                        }
                        Err(e) => {
                            warn!(property_id, error = %e, "Batch indexing failed");
                        }
                    }
                }
                IndexTask::Delete {
                    property_id,
                    document_id,
                } => {
                    if let Err(e) = engine.delete_document(&property_id, &document_id) {
                        warn!(property_id, document_id, error = %e, "Batch delete failed");
                    }
                }
                IndexTask::Clear { property_id } => {
                    if let Err(e) = engine.clear_index(&property_id) {
                        warn!(property_id, error = %e, "Batch clear failed");
                    }
                }
                IndexTask::Shutdown => {
                    info!("Batch indexer shutting down");
                    break;
                }
            }
        }
    }

    /// Queue documents for indexing.
    pub async fn index(&self, property_id: String, documents: Vec<Document>) -> Result<()> {
        self.sender
            .send(IndexTask::Index {
                property_id,
                documents,
            })
            .await
            .map_err(|_| {
                crate::error::SearchError::Index(tantivy::TantivyError::SystemError(
                    "Indexer channel closed".into(),
                ))
            })?;
        Ok(())
    }

    /// Queue a document for deletion.
    pub async fn delete(&self, property_id: String, document_id: String) -> Result<()> {
        self.sender
            .send(IndexTask::Delete {
                property_id,
                document_id,
            })
            .await
            .map_err(|_| {
                crate::error::SearchError::Index(tantivy::TantivyError::SystemError(
                    "Indexer channel closed".into(),
                ))
            })?;
        Ok(())
    }

    /// Queue an index clear operation.
    pub async fn clear(&self, property_id: String) -> Result<()> {
        self.sender
            .send(IndexTask::Clear { property_id })
            .await
            .map_err(|_| {
                crate::error::SearchError::Index(tantivy::TantivyError::SystemError(
                    "Indexer channel closed".into(),
                ))
            })?;
        Ok(())
    }

    /// Shut down the batch indexer.
    pub async fn shutdown(&self) -> Result<()> {
        self.sender.send(IndexTask::Shutdown).await.map_err(|_| {
            crate::error::SearchError::Index(tantivy::TantivyError::SystemError(
                "Indexer channel closed".into(),
            ))
        })?;
        Ok(())
    }

    /// Index documents synchronously (bypasses the queue).
    pub fn index_sync(&self, property_id: &str, documents: Vec<Document>) -> Result<usize> {
        self.engine.index_documents(property_id, documents)
    }

    /// Get the underlying search engine.
    pub fn engine(&self) -> &SearchEngine {
        &self.engine
    }
}

/// Builder for creating Documents from Searchable entities.
pub struct DocumentBuilder;

impl DocumentBuilder {
    /// Build documents from an iterator of Searchable entities.
    pub fn from_searchables<T, I>(entities: I) -> Vec<Document>
    where
        T: crate::Searchable,
        I: IntoIterator<Item = T>,
    {
        entities
            .into_iter()
            .map(|entity| Document::from_searchable(&entity))
            .collect()
    }
}

use laravel::model::update;
use laravel::queue::{Queueable, job};

use crate::actions::blocks::{self, Block};
use crate::actions::plugins;
use crate::models::{Plugin, Post};

/// After a plugin changes version, render its blocks again in every post and page that uses them.
#[derive(Queueable)]
pub struct RerenderPluginBlocks {
    pub plugin_id: u64,
}

#[job]
impl RerenderPluginBlocks {
    pub async fn handle(self) -> laravel::Result<()> {
        let Some(plugin) = Plugin::find(self.plugin_id).await? else {
            return Ok(());
        };

        let ids: Vec<u64> = Post::query().order_by(Post::id).pluck(Post::id).await?;

        for id in ids {
            let Some(mut post) = Post::find(id).await? else {
                continue;
            };
            let Ok(mut content) = blocks::sanitize(post.blocks.clone()) else {
                continue;
            };

            if !content.iter().any(|block| uses(block, &plugin.slug)) {
                continue;
            }

            plugins::render_blocks(&mut content).await?;
            update!(post {
                blocks: serde_json::to_value(&content)?
            })
            .await?;
        }

        Ok(())
    }
}

fn uses(block: &Block, slug: &str) -> bool {
    match block {
        Block::Plugin { plugin, .. } => plugin == slug,
        Block::Columns { columns, .. } => columns
            .iter()
            .flat_map(|column| &column.blocks)
            .any(|block| uses(block, slug)),
        _ => false,
    }
}

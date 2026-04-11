use image::{DynamicImage, ImageFormat};
use sha2::{Digest, Sha256};
use std::io::Cursor;
use std::path::PathBuf;

use crate::error::{AppError, Result};

pub struct ImageInfo {
    pub path: PathBuf,    // <hash>.png
    pub filename: String, // <hash>.png (DBに保存する値)
    pub width: u32,
    pub height: u32,
    pub thumbnail_data: Vec<u8>, // 128x128 PNG
    pub hash: String,
}

pub struct ImageStore {
    base_dir: PathBuf,
}

impl ImageStore {
    pub fn new(base_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&base_dir)?;
        Ok(Self { base_dir })
    }

    pub fn base_dir(&self) -> &std::path::Path {
        &self.base_dir
    }

    /// 画像を保存し、サムネイルを生成する
    /// ファイル名はSHA-256ハッシュ (重複排除)
    pub fn save(&self, png_data: &[u8]) -> Result<ImageInfo> {
        // SHA-256ハッシュをファイル名に使用 (ユーザー入力は使わない)
        let hash = {
            let mut hasher = Sha256::new();
            hasher.update(png_data);
            format!("{:x}", hasher.finalize())
        };

        let filename = format!("{}.png", hash);
        let path = self.base_dir.join(&filename);

        // パストラバーサル検証
        let canonical_base = self.base_dir.canonicalize().map_err(|e| AppError::Io(e))?;
        // pathはbase_dir直下のUUID.pngなので安全だが明示的に確認
        if !path.starts_with(&canonical_base) {
            return Err(AppError::InvalidInput(
                "Path traversal detected".to_string(),
            ));
        }

        // 既存なら再利用 (重複排除)
        if !path.exists() {
            std::fs::write(&path, png_data)?;
        }

        // 画像メタデータとサムネイル生成
        let img = image::load(Cursor::new(png_data), ImageFormat::Png)
            .map_err(|e| AppError::Image(e.to_string()))?;

        let (width, height) = (img.width(), img.height());
        let thumbnail = generate_thumbnail(&img, 128)?;

        Ok(ImageInfo {
            path: path.clone(),
            filename,
            width,
            height,
            thumbnail_data: thumbnail,
            hash,
        })
    }

    /// ファイルパスから画像データを読み込む
    pub fn load(&self, filename: &str) -> Result<Vec<u8>> {
        // ファイル名バリデーション: SHA-256ハッシュ.pngのみ許可
        if !is_valid_filename(filename) {
            return Err(AppError::InvalidInput("Invalid image filename".to_string()));
        }

        let path = self.base_dir.join(filename);

        // パストラバーサル検証
        let canonical_base = self.base_dir.canonicalize()?;
        let canonical_path = path
            .canonicalize()
            .map_err(|_| AppError::InvalidInput("File not found".to_string()))?;

        if !canonical_path.starts_with(&canonical_base) {
            return Err(AppError::InvalidInput(
                "Path traversal detected".to_string(),
            ));
        }

        Ok(std::fs::read(&canonical_path)?)
    }

    /// 孤立ファイル削除 (DBに存在しない画像ファイルを削除)
    pub fn cleanup_orphans(&self, valid_filenames: &[String]) -> Result<usize> {
        let mut removed = 0;
        for entry in std::fs::read_dir(&self.base_dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if !valid_filenames.contains(&name) {
                let _ = std::fs::remove_file(entry.path());
                removed += 1;
            }
        }
        Ok(removed)
    }
}

fn generate_thumbnail(img: &DynamicImage, size: u32) -> Result<Vec<u8>> {
    let thumbnail = img.thumbnail(size, size);
    let mut buf = Vec::new();
    thumbnail
        .write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
        .map_err(|e| AppError::Image(e.to_string()))?;
    Ok(buf)
}

/// ファイル名バリデーション: 64文字の16進数 + ".png" のみ許可
fn is_valid_filename(filename: &str) -> bool {
    if !filename.ends_with(".png") {
        return false;
    }
    let stem = &filename[..filename.len() - 4];
    stem.len() == 64 && stem.chars().all(|c| c.is_ascii_hexdigit())
}

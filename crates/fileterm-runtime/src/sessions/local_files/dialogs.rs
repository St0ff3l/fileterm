pub async fn app_select_local_files(
    app: AppHandle,
    default_path: Option<String>,
) -> Result<Vec<String>, AppError> {
    if app.is_standalone() {
        return Err(AppError::Storage(
            "网页模式请通过浏览器选择文件".to_string(),
        ));
    }
    #[cfg(feature = "desktop")]
    {
        let mut dialog = rfd::AsyncFileDialog::new();
        if let Some(p) = default_path {
            dialog = dialog.set_directory(p);
        }
        // 不加 "All files" filter（&["*"] 在某些平台不匹配任何文件，导致
        // 对话框里所有文件灰显不可选——用户报告"点上传选不到任何文件"）。
        // 不加 filter 默认显示所有文件。
        let result = dialog.pick_files().await.unwrap_or_default();
        Ok(result
            .into_iter()
            .map(|h| h.path().to_string_lossy().into_owned())
            .collect())
    }
    #[cfg(not(feature = "desktop"))]
    {
        let _ = default_path;
        Err(AppError::Storage(
            "桌面端文件选择器在当前构建中不可用".to_string(),
        ))
    }
}

pub async fn app_select_local_directory(
    app: AppHandle,
    default_path: Option<String>,
) -> Result<Option<String>, AppError> {
    if app.is_standalone() {
        return Err(AppError::Storage(
            "网页模式不支持系统目录选择对话框".to_string(),
        ));
    }
    #[cfg(feature = "desktop")]
    {
        let mut dialog = rfd::AsyncFileDialog::new();
        if let Some(p) = default_path {
            dialog = dialog.set_directory(p);
        }
        let result = dialog.pick_folder().await;
        Ok(result.map(|h| h.path().to_string_lossy().into_owned()))
    }
    #[cfg(not(feature = "desktop"))]
    {
        let _ = default_path;
        Err(AppError::Storage(
            "桌面端目录选择器在当前构建中不可用".to_string(),
        ))
    }
}

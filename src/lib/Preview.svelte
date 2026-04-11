<script lang="ts">
  import type { ClipItem } from './types';
  import { getClipContent, formatTime, appIcon } from './api';

  let { item }: { item: ClipItem | null } = $props();

  let fullText = $state<string | null>(null);
  let imageDataUrl = $state<string | null>(null);
  let loading = $state(false);

  $effect(() => {
    fullText = null;
    imageDataUrl = null;
    if (!item) return;

    loading = true;
    getClipContent(item.id).then(c => {
      if (c.kind === 'text') {
        fullText = c.content;
      } else if (c.kind === 'image') {
        const bytes = new Uint8Array(c.content);
        const blob = new Blob([bytes], { type: 'image/png' });
        const url = URL.createObjectURL(blob);
        imageDataUrl = url;
      }
      loading = false;
    }).catch(() => {
      loading = false;
    });

    return () => {
      if (imageDataUrl) URL.revokeObjectURL(imageDataUrl);
    };
  });

  function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  }
</script>

<div class="preview-panel">
  {#if !item}
    <div class="empty">選択してください</div>
  {:else}
    <div class="meta-bar">
      <span class="app">{appIcon(item.sourceApp)} {item.sourceApp ?? 'Unknown'}</span>
      <span class="sep">·</span>
      <span class="time">{formatTime(item.createdAt)}</span>
      <span class="sep">·</span>
      <span class="size">{formatBytes(item.sizeBytes)}</span>
    </div>

    <div class="content-area">
      {#if loading}
        <div class="empty">読み込み中...</div>
      {:else if item.kind === 'image'}
        {#if imageDataUrl}
          <img src={imageDataUrl} alt="clipboard" class="preview-image" />
        {:else}
          <div class="empty">画像を読み込めません</div>
        {/if}
      {:else}
        <pre class="text-content">{fullText ?? item.preview}</pre>
      {/if}
    </div>
  {/if}
</div>

<style>
  .preview-panel {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--bg);
  }

  .meta-bar {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 14px;
    border-bottom: 1px solid var(--border);
    font-size: 11px;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .app {
    font-weight: 500;
    color: var(--text);
  }

  .sep {
    opacity: 0.4;
  }

  .content-area {
    flex: 1;
    overflow: auto;
    padding: 14px;
  }

  .text-content {
    margin: 0;
    font-family: 'SF Mono', 'Menlo', 'Monaco', monospace;
    font-size: 12px;
    line-height: 1.6;
    color: var(--text);
    white-space: pre-wrap;
    word-break: break-all;
  }

  .preview-image {
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
    display: block;
    border-radius: 4px;
  }

  .empty {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 100%;
    color: var(--text-muted);
    font-size: 13px;
  }
</style>

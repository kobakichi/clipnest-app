<script lang="ts">
  import type { ClipItem } from './types';
  import { appIcon } from './api';

  interface Props {
    item: ClipItem;
    selected: boolean;
    onclick: () => void;
  }

  let { item, selected, onclick }: Props = $props();
</script>

<div
  class="clip-item"
  class:selected
  role="option"
  aria-selected={selected}
  tabindex="-1"
  {onclick}
  onkeydown={(e) => e.key === 'Enter' && onclick()}
>
  <span class="app-icon" title={item.sourceApp ?? ''}>{appIcon(item.sourceApp)}</span>
  {#if item.kind === 'image'}
    <span class="image-badge">IMAGE</span>
    <span class="preview image-label">{item.preview}</span>
  {:else}
    <span class="preview">{item.preview}</span>
  {/if}
</div>

<style>
  .clip-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 12px;
    cursor: pointer;
    border-bottom: 1px solid var(--border-light);
    transition: background 0.08s;
    user-select: none;
  }

  .clip-item:hover {
    background: var(--hover);
  }

  .clip-item.selected {
    background: var(--accent);
  }

  .app-icon {
    font-size: 14px;
    flex-shrink: 0;
    line-height: 1;
  }

  .preview {
    flex: 1;
    min-width: 0;
    font-size: 13px;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    line-height: 1.4;
  }

  .image-badge {
    font-size: 9px;
    font-weight: 600;
    letter-spacing: 0.05em;
    padding: 2px 5px;
    border-radius: 3px;
    background: var(--badge-image-bg);
    color: var(--badge-image-text);
    flex-shrink: 0;
  }

  .image-label {
    color: var(--text-muted);
    font-size: 11px;
  }

  .clip-item.selected .preview {
    color: var(--accent-text);
  }
</style>

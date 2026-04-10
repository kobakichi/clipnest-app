<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import SearchBar from '$lib/SearchBar.svelte';
  import ClipItemComponent from '$lib/ClipItem.svelte';
  import Preview from '$lib/Preview.svelte';
  import SettingsPanel from '$lib/SettingsPanel.svelte';
  import { searchClips, listRecent, deleteClip } from '$lib/api';
  import type { ClipItem, UnlistenFn } from '$lib/types';

  let items: ClipItem[] = $state([]);
  let selectedIndex = $state(0);
  let query = $state('');
  let loading = $state(false);
  let listEl: HTMLElement | null = null;
  let unlisten: UnlistenFn | null = null;

  let selectedItem = $derived(items[selectedIndex] ?? null);
  let showSettings = $state(false);
  let searchInputEl = $state<HTMLInputElement | null>(null);

  // 設定を閉じたら検索欄にフォーカスを戻す
  $effect(() => {
    if (!showSettings) searchInputEl?.focus();
  });

  onMount(async () => {
    await load('');
    window.addEventListener('keydown', handleGlobalKey);

    unlisten = await listen('clip-added', () => {
      load(query);
    });
  });

  onDestroy(() => {
    window.removeEventListener('keydown', handleGlobalKey);
    unlisten?.();
  });

  async function load(q: string) {
    loading = true;
    try {
      items = q.trim()
        ? await searchClips(q, 50, 0)
        : await listRecent(50);
      selectedIndex = 0;
    } catch (e) {
      console.error(e);
    } finally {
      loading = false;
    }
  }

  function handleSearch(value: string) {
    query = value;
    load(value);
  }

  function handleGlobalKey(e: KeyboardEvent) {
    if (showSettings) return; // 設定パネル表示中はリスト操作を無効化
    switch (e.key) {
      case 'ArrowDown':
        e.preventDefault();
        selectedIndex = Math.min(selectedIndex + 1, items.length - 1);
        scrollToSelected();
        break;
      case 'ArrowUp':
        e.preventDefault();
        selectedIndex = Math.max(selectedIndex - 1, 0);
        scrollToSelected();
        break;
      case 'Enter':
        e.preventDefault();
        if (items[selectedIndex]) pasteItem(items[selectedIndex]);
        break;
      case 'Delete':
      case 'Backspace':
        if (e.metaKey && items[selectedIndex]) {
          e.preventDefault();
          removeItem(items[selectedIndex]);
        }
        break;
    }
  }

  function scrollToSelected() {
    const el = listEl?.querySelectorAll('[role="option"]')[selectedIndex];
    el?.scrollIntoView({ block: 'nearest' });
  }

  async function pasteItem(item: ClipItem) {
    try {
      await invoke('paste_clip', { id: item.id });
    } catch (e) {
      console.error('Paste failed:', e);
    }
  }

  async function removeItem(item: ClipItem) {
    await deleteClip(item.id);
    items = items.filter(i => i.id !== item.id);
    selectedIndex = Math.min(selectedIndex, items.length - 1);
  }
</script>

<div class="app">
  <SearchBar value={query} onchange={handleSearch} placeholder="クリップボードを検索..." bind:inputRef={searchInputEl} />

  <div class="main">
    <!-- 左: リスト -->
    <div class="list-panel" bind:this={listEl} role="listbox" aria-label="クリップボード履歴">
      {#if loading}
        <div class="empty">読み込み中...</div>
      {:else if items.length === 0}
        <div class="empty">
          {query ? '見つかりませんでした' : 'コピーしたものがここに表示されます'}
        </div>
      {:else}
        {#each items as item, i}
          <ClipItemComponent
            {item}
            selected={i === selectedIndex}
            onclick={() => { selectedIndex = i; pasteItem(item); }}
          />
        {/each}
      {/if}
    </div>

    <!-- 区切り線 -->
    <div class="divider"></div>

    <!-- 右: プレビュー / 設定 -->
    <div class="preview-wrap">
      {#if showSettings}
        <SettingsPanel onclose={() => { showSettings = false; }} />
      {:else}
        <Preview item={selectedItem} />
      {/if}
    </div>
  </div>

  <div class="footer">
    <span>↑↓ 選択</span>
    <span>Enter ペースト</span>
    <span>⌘⌫ 削除</span>
    <button class="settings-btn" onclick={() => { showSettings = !showSettings; }} title="設定">
      ⚙
    </button>
  </div>
</div>

<style>
  :global(:root) {
    --bg: #ffffff;
    --bg-search: #f8f8f8;
    --text: #1a1a1a;
    --text-muted: #888;
    --border: #e0e0e0;
    --border-light: #f0f0f0;
    --hover: #f5f5f5;
    --accent: #0066ff;
    --accent-text: #ffffff;
    --badge-image-bg: #e8f4ff;
    --badge-image-text: #0066ff;
    --footer-bg: #f8f8f8;
  }

  @media (prefers-color-scheme: dark) {
    :global(:root) {
      --bg: #1e1e1e;
      --bg-search: #252525;
      --text: #e8e8e8;
      --text-muted: #666;
      --border: #333;
      --border-light: #2a2a2a;
      --hover: #2a2a2a;
      --accent: #2979ff;
      --accent-text: #ffffff;
      --badge-image-bg: #1a2a3a;
      --badge-image-text: #5ba3f5;
      --footer-bg: #252525;
    }
  }

  :global(*, *::before, *::after) {
    box-sizing: border-box;
    margin: 0;
    padding: 0;
  }

  :global(body) {
    background: var(--bg);
    font-family: -apple-system, BlinkMacSystemFont, 'Helvetica Neue', sans-serif;
    -webkit-font-smoothing: antialiased;
    overflow: hidden;
  }

  .app {
    display: flex;
    flex-direction: column;
    height: 100vh;
    background: var(--bg);
    border-radius: 12px;
    overflow: hidden;
  }

  .main {
    flex: 1;
    display: flex;
    overflow: hidden;
  }

  .list-panel {
    width: 300px;
    flex-shrink: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
  }

  .list-panel::-webkit-scrollbar {
    width: 4px;
  }

  .list-panel::-webkit-scrollbar-thumb {
    background: var(--border);
    border-radius: 2px;
  }

  .divider {
    width: 1px;
    background: var(--border);
    flex-shrink: 0;
  }

  .preview-wrap {
    flex: 1;
    overflow: hidden;
  }

  .empty {
    padding: 40px 20px;
    text-align: center;
    color: var(--text-muted);
    font-size: 13px;
  }

  .footer {
    display: flex;
    gap: 16px;
    justify-content: center;
    padding: 6px 14px;
    background: var(--footer-bg);
    border-top: 1px solid var(--border);
    font-size: 13px;
    color: var(--text-muted);
  }

  .footer span {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .settings-btn {
    margin-left: auto;
    border: none;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    font-size: 20px;
    padding: 2px 6px;
    border-radius: 4px;
    line-height: 1;
  }

  .settings-btn:hover {
    color: var(--text);
    background: var(--hover);
  }
</style>

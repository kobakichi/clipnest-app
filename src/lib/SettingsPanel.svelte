<script lang="ts">
  import { onMount } from 'svelte';
  import { getSettings, saveSettings, updateHotkey } from './api';
  import type { AppSettings } from './types';

  let { onclose }: { onclose: () => void } = $props();

  let settings = $state<AppSettings>({ maxItems: 1000, maxAgeDays: 30, hotkey: 'Super+Shift+C' });
  let saving = $state(false);
  let saved = $state(false);
  let hotkeyError = $state('');
  let recording = $state(false);
  let hotkeyDisplay = $state('');
  let hotkeyInputEl = $state<HTMLInputElement | null>(null);
  let panelEl = $state<HTMLDivElement | null>(null);

  onMount(() => {
    panelEl?.focus();
  });

  $effect(() => {
    getSettings().then(s => {
      settings = s;
      hotkeyDisplay = formatHotkey(s.hotkey);
    });
  });

  function formatHotkey(raw: string): string {
    return raw.split('+').map(t => {
      switch (t.toUpperCase()) {
        case 'SUPER': case 'CMD': case 'COMMAND': return '⌘';
        case 'SHIFT': return '⇧';
        case 'ALT': case 'OPTION': return '⌥';
        case 'CTRL': case 'CONTROL': return '⌃';
        default: return t.toUpperCase();
      }
    }).join('');
  }

  function codeToKey(code: string): string | null {
    if (code.startsWith('Key')) return code.slice(3);
    if (code.startsWith('Digit')) return code.slice(5);
    if (/^F\d+$/.test(code)) return code;
    const map: Record<string, string> = {
      Space: 'Space', Comma: ',', Period: '.', Slash: '/',
      Semicolon: ';', Quote: "'", BracketLeft: '[', BracketRight: ']',
      Backslash: '\\', Minus: '-', Equal: '=', Backquote: '`',
    };
    return map[code] ?? null;
  }

  function captureKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopImmediatePropagation();
      hotkeyInputEl?.blur();
      return;
    }

    const key = codeToKey(e.code);
    if (!key) return; // 修飾キー単体は無視

    const mods: string[] = [];
    if (e.metaKey)  mods.push('Super');
    if (e.ctrlKey)  mods.push('Ctrl');
    if (e.altKey)   mods.push('Alt');
    if (e.shiftKey) mods.push('Shift');
    if (mods.length === 0) return; // 修飾キーなしは無効

    e.preventDefault();
    e.stopImmediatePropagation();

    const raw = [...mods, key].join('+');
    settings = { ...settings, hotkey: raw };
    hotkeyDisplay = formatHotkey(raw);
    hotkeyError = '';
    hotkeyInputEl?.blur();
  }

  async function handleSave() {
    saving = true;
    hotkeyError = '';
    try {
      await updateHotkey(settings.hotkey);
      await saveSettings(settings);
      saved = true;
      setTimeout(() => { saved = false; onclose(); }, 1000);
    } catch (e: unknown) {
      hotkeyError = '無効なキーの組み合わせです';
    } finally {
      saving = false;
    }
  }
</script>

<div class="panel" bind:this={panelEl} tabindex="-1">
  <div class="header">
    <span class="title">設定</span>
    <button class="close-btn" onclick={onclose}>✕</button>
  </div>

  <div class="body">
    <section>
      <h3>ホットキー</h3>
      <div class="field">
        <span class="label">表示 / 非表示</span>
        <input
          bind:this={hotkeyInputEl}
          class="hotkey-input"
          class:recording
          type="text"
          readonly
          value={recording ? '' : (hotkeyDisplay || settings.hotkey)}
          placeholder={recording ? 'キーを押してください...' : ''}
          onfocus={() => { recording = true; }}
          onblur={() => { recording = false; }}
          onkeydown={captureKey}
        />
        {#if hotkeyError}
          <p class="error">{hotkeyError}</p>
        {:else}
          <p class="hint">クリックして記録 · 修飾キー(⌘/⇧/⌥/⌃)と文字キーの組み合わせ · Esc でキャンセル</p>
        {/if}
      </div>
    </section>

    <section>
      <h3>履歴の保持</h3>

      <label class="field">
        <span class="label">最大件数</span>
        <div class="input-row">
          <input type="number" min="100" max="10000" step="100" bind:value={settings.maxItems} />
          <span class="unit">件</span>
        </div>
        <p class="hint">100 〜 10,000 件</p>
      </label>

      <label class="field">
        <span class="label">保存期間</span>
        <div class="input-row">
          <input type="number" min="1" max="365" step="1" bind:value={settings.maxAgeDays} />
          <span class="unit">日</span>
        </div>
        <p class="hint">1 〜 365 日（自動削除は1時間ごとに実行）</p>
      </label>
    </section>
  </div>

  <div class="footer">
    <button class="save-btn" onclick={handleSave} disabled={saving || recording}>
      {#if saving}保存中...{:else if saved}保存しました ✓{:else}保存{/if}
    </button>
  </div>
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--bg);
  }

  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 16px;
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }

  .title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
  }

  .close-btn {
    border: none;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    font-size: 12px;
    padding: 2px 6px;
    border-radius: 4px;
  }

  .close-btn:hover {
    background: var(--hover);
    color: var(--text);
  }

  .body {
    flex: 1;
    overflow-y: auto;
    padding: 20px 16px;
  }

  section {
    margin-bottom: 24px;
  }

  h3 {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.5px;
    margin-bottom: 14px;
  }

  .field {
    display: block;
    margin-bottom: 16px;
  }

  .label {
    display: block;
    font-size: 13px;
    font-weight: 500;
    color: var(--text);
    margin-bottom: 6px;
  }

  .hotkey-input {
    width: 100%;
    padding: 7px 12px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-search);
    color: var(--text);
    font-size: 15px;
    font-weight: 600;
    letter-spacing: 2px;
    cursor: pointer;
    outline: none;
    caret-color: transparent;
  }

  .hotkey-input:focus,
  .hotkey-input.recording {
    border-color: var(--accent);
    cursor: text;
    letter-spacing: normal;
    font-size: 12px;
    font-weight: normal;
    font-style: italic;
    color: var(--accent);
  }

  .input-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  input[type="number"] {
    width: 100px;
    padding: 6px 10px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-search);
    color: var(--text);
    font-size: 13px;
    outline: none;
  }

  input[type="number"]:focus {
    border-color: var(--accent);
  }

  .unit {
    font-size: 13px;
    color: var(--text-muted);
  }

  .hint {
    font-size: 11px;
    color: var(--text-muted);
    margin-top: 4px;
  }

  .error {
    font-size: 11px;
    color: #e53935;
    margin-top: 4px;
  }

  .footer {
    padding: 12px 16px;
    border-top: 1px solid var(--border);
    flex-shrink: 0;
  }

  .save-btn {
    width: 100%;
    padding: 8px;
    background: var(--accent);
    color: var(--accent-text);
    border: none;
    border-radius: 6px;
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
    transition: opacity 0.1s;
  }

  .save-btn:disabled {
    opacity: 0.6;
    cursor: default;
  }

  .save-btn:not(:disabled):hover {
    opacity: 0.85;
  }
</style>

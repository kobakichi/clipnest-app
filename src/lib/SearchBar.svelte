<script lang="ts">
  interface Props {
    value: string;
    onchange: (value: string) => void;
    placeholder?: string;
    inputRef?: HTMLInputElement | null;
  }

  let { value = $bindable(''), onchange, placeholder = '検索...', inputRef = $bindable(null) }: Props = $props();

  let debounceTimer: ReturnType<typeof setTimeout>;

  function handleInput(e: Event) {
    const input = e.target as HTMLInputElement;
    value = input.value;
    clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => {
      onchange(value);
    }, 300);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      value = '';
      onchange('');
    }
  }
</script>

<div class="search-bar">
  <span class="icon">🔍</span>
  <input
    type="text"
    {placeholder}
    bind:value
    bind:this={inputRef}
    oninput={handleInput}
    onkeydown={handleKeydown}
    autocomplete="off"
    spellcheck="false"
  />
  {#if value}
    <button class="clear" onclick={() => { value = ''; onchange(''); }}>✕</button>
  {/if}
</div>

<style>
  .search-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 14px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-search);
  }

  .icon {
    font-size: 14px;
    opacity: 0.5;
    flex-shrink: 0;
  }

  input {
    flex: 1;
    border: none;
    background: transparent;
    font-size: 15px;
    color: var(--text);
    outline: none;
    padding: 0;
  }

  input::placeholder {
    color: var(--text-muted);
  }

  .clear {
    border: none;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    font-size: 12px;
    padding: 2px 4px;
    border-radius: 4px;
    line-height: 1;
  }

  .clear:hover {
    color: var(--text);
    background: var(--hover);
  }
</style>

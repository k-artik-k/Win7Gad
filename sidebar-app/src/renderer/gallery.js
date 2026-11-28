(async function initGallery() {
  const api = window.sidebarUI;
  if (!api) return;

  const grid = document.getElementById('gadgetGrid');
  const emptyMsg = document.getElementById('emptyMsg');
  const searchInput = document.getElementById('searchInput');
  const searchClear = document.getElementById('searchClear');
  const btnPrev = document.getElementById('btnPrevPage');
  const btnNext = document.getElementById('btnNextPage');
  const pageLabel = document.getElementById('pageLabel');
  const btnSidebarToggle = document.getElementById('btnSidebarToggle');
  const btnDetailsToggle = document.getElementById('btnDetailsToggle');
  const detailsToggleLabel = document.getElementById('detailsToggleLabel');
  const detailsArea = document.getElementById('detailsArea');
  const detailName = document.getElementById('detailName');
  const detailVersion = document.getElementById('detailVersion');
  const detailAuthor = document.getElementById('detailAuthor');
  const detailCopyright = document.getElementById('detailCopyright');
  const detailDesc = document.getElementById('detailDesc');
  const btnAddSelected = document.getElementById('btnAddSelected');
  const btnRestoreDefaults = document.getElementById('btnRestoreDefaults');
  const ctxMenu = document.getElementById('ctxMenu');

  document.getElementById('winMin').addEventListener('click', () => api.windowAction('minimize'));
  document.getElementById('winMax').addEventListener('click', () => api.windowAction('maximize'));
  document.getElementById('winClose').addEventListener('click', () => api.windowAction('close'));

  const PAGE_SIZE = 8;
  let state = await api.getState();
  let page = 0;
  let query = '';
  let selectedId = state.gadgets[0]?.id || null;
  let ctxTargetId = null;
  let detailsOpen = true;

  function syncDetailsState() {
    detailsArea.classList.toggle('collapsed', !detailsOpen);
    btnDetailsToggle.classList.toggle('expanded', detailsOpen);
    detailsToggleLabel.textContent = detailsOpen ? 'Hide details' : 'Show details';
  }
  syncDetailsState();

  btnDetailsToggle.addEventListener('click', () => {
    detailsOpen = !detailsOpen;
    syncDetailsState();
  });
  detailsToggleLabel.addEventListener('click', () => {
    detailsOpen = !detailsOpen;
    syncDetailsState();
  });

  function updateSidebarButton() {
    btnSidebarToggle.textContent = state.sidebarVisible ? 'Hide Sidebar Dock' : 'Show Sidebar Dock';
  }

  function renderDetails() {
    const g = (state.gadgets || []).find((x) => x.id === selectedId);
    if (!g) {
      detailName.textContent = 'Select a gadget';
      detailVersion.textContent = '';
      detailAuthor.textContent = '';
      detailCopyright.textContent = '';
      detailDesc.textContent = '';
      btnAddSelected.disabled = true;
      return;
    }
    detailName.textContent = g.name;
    detailVersion.textContent = g.version ? `v${g.version}` : '';
    detailAuthor.textContent = g.authorName ? `By ${g.authorName}` : '';
    detailCopyright.textContent = g.copyright || '';
    detailDesc.textContent = g.description || '';
    btnAddSelected.disabled = false;
  }

  function renderGrid() {
    const list = (state.gadgets || []).filter((g) => {
      if (!query) return true;
      const q = query.toLowerCase();
      return (
        g.name.toLowerCase().includes(q) ||
        (g.description || '').toLowerCase().includes(q) ||
        (g.authorName || '').toLowerCase().includes(q)
      );
    });

    const totalPages = Math.max(1, Math.ceil(list.length / PAGE_SIZE));
    if (page >= totalPages) page = totalPages - 1;
    if (page < 0) page = 0;

    pageLabel.textContent = `Page ${page + 1} of ${totalPages}`;
    btnPrev.disabled = page === 0;
    btnNext.disabled = page >= totalPages - 1;

    grid.innerHTML = '';
    emptyMsg.classList.toggle('hidden', list.length > 0);

    const slice = list.slice(page * PAGE_SIZE, (page + 1) * PAGE_SIZE);
    for (const g of slice) {
      const card = document.createElement('div');
      card.className = 'gadgetCard' + (g.id === selectedId ? ' selected' : '');
      card.dataset.gadgetId = g.id;

      const count = (state.activeByGadgetId && state.activeByGadgetId[g.id]) || 0;
      const badgeHtml = count > 0 ? `<span class="activeBadge" title="${count} active on desktop">${count}</span>` : '';

      card.innerHTML = `
        <div class="cardIconWrap">
          <img class="cardIcon" src="${g.iconUrl || g.defaultImageUrl}" alt="${g.name}" />
          ${badgeHtml}
        </div>
        <div class="cardTitle" title="${g.name}">${g.name}</div>
      `;

      card.addEventListener('click', () => {
        selectedId = g.id;
        renderGrid();
        renderDetails();
      });

      card.addEventListener('dblclick', () => {
        api.addGadget(g.id, Boolean(state.sidebarVisible));
      });

      card.addEventListener('contextmenu', (e) => {
        e.preventDefault();
        selectedId = g.id;
        ctxTargetId = g.id;
        renderGrid();
        renderDetails();
        ctxMenu.style.left = `${Math.min(e.clientX, window.innerWidth - 165)}px`;
        ctxMenu.style.top = `${Math.min(e.clientY, window.innerHeight - 105)}px`;
        ctxMenu.classList.remove('hidden');
      });

      grid.appendChild(card);
    }

    renderDetails();
    updateSidebarButton();
  }

  document.addEventListener('click', () => ctxMenu.classList.add('hidden'));

  document.getElementById('ctxAddDesktop').addEventListener('click', () => {
    if (ctxTargetId) api.addGadget(ctxTargetId, false);
  });
  document.getElementById('ctxAddSidebar').addEventListener('click', async () => {
    if (!state.sidebarVisible) await api.setSidebarVisible(true);
    if (ctxTargetId) api.addGadget(ctxTargetId, true);
  });
  document.getElementById('ctxRemove').addEventListener('click', () => {
    if (ctxTargetId) api.hideBuiltinGadget(ctxTargetId);
  });

  btnPrev.addEventListener('click', () => {
    if (page > 0) {
      page--;
      renderGrid();
    }
  });
  btnNext.addEventListener('click', () => {
    page++;
    renderGrid();
  });

  searchInput.addEventListener('input', () => {
    query = searchInput.value.trim();
    searchClear.classList.toggle('hidden', query.length === 0);
    page = 0;
    renderGrid();
  });
  searchClear.addEventListener('click', () => {
    searchInput.value = '';
    query = '';
    searchClear.classList.add('hidden');
    page = 0;
    renderGrid();
  });

  btnSidebarToggle.addEventListener('click', () => {
    api.setSidebarVisible(!state.sidebarVisible);
  });

  btnAddSelected.addEventListener('click', () => {
    if (selectedId) api.addGadget(selectedId, Boolean(state.sidebarVisible));
  });

  btnRestoreDefaults.addEventListener('click', () => {
    api.restoreDefaults();
  });

  api.onStateUpdated((nextState) => {
    state = nextState;
    renderGrid();
  });

  renderGrid();
})();

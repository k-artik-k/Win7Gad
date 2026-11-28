(async function initSidebarRail() {
  const api = window.sidebarUI;
  if (!api) return;

  const rail = document.getElementById('rail');
  const btnAdd = document.getElementById('btnAdd');
  const btnSide = document.getElementById('btnSide');
  const btnCollapse = document.getElementById('btnCollapse');
  const btnBottomGallery = document.getElementById('btnBottomGallery');
  const pager = document.getElementById('pager');
  const btnPrev = document.getElementById('btnPrev');
  const btnNext = document.getElementById('btnNext');
  const pageText = document.getElementById('pageText');
  const dropHint = document.getElementById('dropHint');

  let state = await api.getState();
  let currentPage = 0;
  let totalPages = 1;

  function render(st) {
    state = st;
    rail.classList.toggle('dock-left', st.dockSide === 'left');
    rail.classList.toggle('dock-right', st.dockSide !== 'left');
    const dockedCount = (st.instances || []).filter((i) => i.docked).length;
    dropHint.classList.toggle('empty', dockedCount === 0);
  }

  render(state);

  api.onStateUpdated(render);
  api.onPaginationUpdated((info) => {
    currentPage = info.currentPage || 0;
    totalPages = info.totalPages || 1;
    pager.classList.toggle('hidden', totalPages <= 1);
    pageText.textContent = `${currentPage + 1}/${totalPages}`;
  });

  btnAdd.addEventListener('click', () => api.openGallery());
  btnBottomGallery.addEventListener('click', () => api.openGallery());
  btnSide.addEventListener('click', () => {
    const nextSide = state.dockSide === 'left' ? 'right' : 'left';
    api.setDockSide(nextSide);
  });
  btnCollapse.addEventListener('click', () => api.setSidebarVisible(false));
  btnPrev.addEventListener('click', () => {
    if (currentPage > 0) api.setPage(currentPage - 1);
  });
  btnNext.addEventListener('click', () => {
    if (currentPage + 1 < totalPages) api.setPage(currentPage + 1);
  });
})();

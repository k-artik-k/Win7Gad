(function initGadgetHost() {
  const api = window.__GADGET_HOST_API__;
  if (!api || !api.context || !api.context.gadget) return;

  const { context } = api;
  const HOVER_BAR_WIDTH = 28;
  const stage = document.getElementById('stage');
  const wrap = document.getElementById('gadgetWrap');
  const frame = document.getElementById('gadgetFrame');
  const hoverBar = document.getElementById('hoverBar');
  const btnClose = document.getElementById('btnClose');
  const btnDock = document.getElementById('btnDock');
  const btnOptions = document.getElementById('btnOptions');
  const btnDrag = document.getElementById('btnDrag');
  const moveOverlay = document.getElementById('moveOverlay');

  let docked = context.instance ? Boolean(context.instance.docked) : true;
  let dockSide = context.dockSide || 'right';
  let contentWidth = docked ? 130 : 180;
  let contentHeight = 140;
  let hideTimer = null;

  function applyLayout() {
    const hoverOnLeft = docked && dockSide === 'right';
    wrap.style.left = hoverOnLeft ? `${HOVER_BAR_WIDTH}px` : '0px';
    wrap.style.top = '0px';
    wrap.style.width = `${contentWidth}px`;
    wrap.style.height = `${contentHeight}px`;

    hoverBar.style.left = hoverOnLeft ? '2px' : `${contentWidth + 2}px`;
    hoverBar.style.top = '2px';

    btnDock.classList.toggle('docked', docked);
    btnDock.classList.toggle('floating', !docked);
    btnDock.title = docked ? 'Detach from Sidebar' : 'Attach to Sidebar';
  }

  function showHover() {
    if (hideTimer) {
      clearTimeout(hideTimer);
      hideTimer = null;
    }
    stage.classList.add('hovered');
  }

  function scheduleHideHover() {
    if (hideTimer) clearTimeout(hideTimer);
    hideTimer = setTimeout(() => {
      stage.classList.remove('hovered');
    }, 240);
  }

  stage.addEventListener('mouseenter', showHover);
  stage.addEventListener('mousemove', showHover);
  stage.addEventListener('mouseleave', scheduleHideHover);

  btnClose.addEventListener('click', (e) => {
    e.stopPropagation();
    api.close();
  });

  btnDock.addEventListener('click', (e) => {
    e.stopPropagation();
    api.toggleDock();
  });

  btnOptions.classList.add('hidden');
  btnOptions.addEventListener('click', (e) => {
    e.stopPropagation();
    try {
      if (frame.contentWindow && typeof frame.contentWindow.__openSettingsDialog === 'function') {
        frame.contentWindow.__openSettingsDialog();
      }
    } catch (err) {
      console.error(err);
    }
  });

  api.onHasOptions((hasOpt) => {
    btnOptions.classList.toggle('hidden', !hasOpt);
  });

  api.onOpenOptionsTrigger(() => {
    try {
      if (frame.contentWindow && typeof frame.contentWindow.__openSettingsDialog === 'function') {
        frame.contentWindow.__openSettingsDialog();
      }
    } catch (err) {
      console.error(err);
    }
  });

  api.onHostConfigChanged((cfg) => {
    docked = Boolean(cfg.docked);
    dockSide = cfg.dockSide || dockSide;
    applyLayout();
    try {
      if (frame.contentWindow && typeof frame.contentWindow.__setDockStateFromHost === 'function') {
        frame.contentWindow.__setDockStateFromHost(docked, dockSide);
      }
    } catch (err) {
      console.error(err);
    }
  });

  api.onFlyoutHidden(() => {
    try {
      if (frame.contentWindow && typeof frame.contentWindow.__onFlyoutHiddenFromHost === 'function') {
        frame.contentWindow.__onFlyoutHiddenFromHost();
      }
    } catch {
      // ignore
    }
  });

  api.onFlashMove(() => {
    moveOverlay.classList.add('active');
    showHover();
  });

  // Dragging logic for both the drag grip button and Context-Menu "Move" mode
  let dragging = false;
  function beginDrag(e) {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    dragging = true;
    api.dragStart(e.screenX, e.screenY);
  }
  btnDrag.addEventListener('mousedown', beginDrag);
  moveOverlay.addEventListener('mousedown', beginDrag);

  window.addEventListener('mousemove', (e) => {
    if (!dragging) return;
    api.dragMove(e.screenX, e.screenY);
  });
  window.addEventListener('mouseup', () => {
    if (!dragging) return;
    dragging = false;
    moveOverlay.classList.remove('active');
    api.dragEnd();
  });

  // Sync iframe hover and size cleanly
  frame.addEventListener('load', () => {
    try {
      const fDoc = frame.contentDocument;
      if (fDoc) {
        fDoc.addEventListener('mousemove', showHover);
        fDoc.addEventListener('mouseenter', showHover);
      }
      const fBody = fDoc && fDoc.body;
      if (fBody) {
        const updateFromBody = () => {
          const cs = frame.contentWindow.getComputedStyle(fBody);
          const w = parseFloat(fBody.style.width) || parseFloat(cs.width) || fBody.scrollWidth;
          const h = parseFloat(fBody.style.height) || parseFloat(cs.height) || fBody.scrollHeight;
          if (w > 10 && h > 10 && (Math.round(w) !== contentWidth || Math.round(h) !== contentHeight)) {
            contentWidth = Math.round(w);
            contentHeight = Math.round(h);
            applyLayout();
          }
        };
        updateFromBody();
        const mo = new MutationObserver(updateFromBody);
        mo.observe(fBody, { attributes: true, attributeFilter: ['style', 'class'] });
        try {
          new frame.contentWindow.ResizeObserver(updateFromBody).observe(fBody);
        } catch {
          // ignore
        }
      }
    } catch {
      // ignore
    }
  });

  applyLayout();
  frame.src = context.gadget.entryUrl;
})();

// Photo / document upload with an in-app cropper (the file APIs, canvas
// encoding and pointer dragging are beyond the Topcoat runtime expressions).
//
// Any `<input type="file" data-upload="<url>" data-mode="photo|doc">`
// (rendered by `upload_button` in src/views/rooms/widgets.rs) opens the
// `#cropper` dialog when a file is picked:
// - Images: crop (move / resize the box, aspect presets), rotate, then resize
//   (photos ≤ 640 px, documents ≤ 2000 px on the long side) and encode as WebP
//   (JPEG where the browser can't encode WebP).
// - PDFs (documents only): uploaded as they are, up to 4 MB.
// The result is POSTed to the url as the raw body. On success the dialog
// closes and `#rooms-refresh` is clicked with the server's message as its
// value, which shows a toast and re-renders the shards.
(() => {
  const MAX_BYTES = 4 * 1024 * 1024;
  const LIMITS = { photo: 640, doc: 2000 };
  const QUALITY = { photo: 0.82, doc: 0.8 };
  const MIN_BOX = 24; // px on screen

  const $ = (id) => document.getElementById(id);
  let state = null;

  const supportsWebp = (() => {
    try {
      const c = document.createElement('canvas');
      c.width = c.height = 1;
      return c.toDataURL('image/webp').startsWith('data:image/webp');
    } catch {
      return false;
    }
  })();

  const fmtSize = (n) => (n >= 1024 * 1024 ? `${(n / 1024 / 1024).toFixed(1)} MB` : `${Math.ceil(n / 1024)} KB`);

  const showError = (text) => {
    const el = $('cropper-error');
    el.textContent = text || '';
    el.hidden = !text;
  };

  const setBusy = (busy) => {
    $('cropper-save').disabled = busy;
    $('cropper-cancel').disabled = busy;
    $('cropper-spin').hidden = !busy;
    if (state) state.busy = busy;
  };

  const loadImage = (file) =>
    new Promise((resolve, reject) => {
      const url = URL.createObjectURL(file);
      const img = new Image();
      img.onload = () => resolve({ img, url });
      img.onerror = () => {
        URL.revokeObjectURL(url);
        reject(new Error('This image format can\u2019t be opened here. Use a JPEG or PNG photo.'));
      };
      img.src = url;
    });

  // The image turned by `rot` quarter turns, capped so huge photos stay fast.
  const rotated = () => {
    const { img, rot } = state;
    const cap = 4096 / Math.max(img.naturalWidth, img.naturalHeight);
    const k = Math.min(1, cap);
    const w = Math.round(img.naturalWidth * k);
    const h = Math.round(img.naturalHeight * k);
    const turn = ((rot % 4) + 4) % 4;
    const c = document.createElement('canvas');
    c.width = turn % 2 ? h : w;
    c.height = turn % 2 ? w : h;
    const g = c.getContext('2d');
    g.translate(c.width / 2, c.height / 2);
    g.rotate((turn * Math.PI) / 2);
    g.drawImage(img, -w / 2, -h / 2, w, h);
    return c;
  };

  // Largest box with the aspect (width / height in image pixels), centred.
  const fullBox = (aspect) => {
    const { src } = state;
    if (!aspect) return { x: 0, y: 0, w: 1, h: 1 };
    const ratio = src.width / src.height;
    let w = 1;
    let h = ratio / aspect;
    if (h > 1) {
      h = 1;
      w = aspect / ratio;
    }
    return { x: (1 - w) / 2, y: (1 - h) / 2, w, h };
  };

  const layout = () => {
    const { src } = state;
    const stage = $('cropper-stage');
    const maxW = stage.clientWidth || 600;
    const maxH = Math.max(220, Math.min(window.innerHeight * 0.55, 560));
    const scale = Math.min(maxW / src.width, maxH / src.height, 1);
    const dw = Math.max(1, Math.round(src.width * scale));
    const dh = Math.max(1, Math.round(src.height * scale));
    const canvas = $('cropper-canvas');
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(dw * dpr);
    canvas.height = Math.round(dh * dpr);
    canvas.style.width = `${dw}px`;
    canvas.style.height = `${dh}px`;
    canvas.getContext('2d').drawImage(src, 0, 0, canvas.width, canvas.height);
    const frame = $('cropper-frame');
    frame.style.width = `${dw}px`;
    frame.style.height = `${dh}px`;
    state.dw = dw;
    state.dh = dh;
    drawBox();
  };

  const drawBox = () => {
    const { box, dw, dh } = state;
    const el = $('cropper-box');
    el.style.left = `${box.x * dw}px`;
    el.style.top = `${box.y * dh}px`;
    el.style.width = `${box.w * dw}px`;
    el.style.height = `${box.h * dh}px`;
    const out = outputSize();
    $('cropper-info').textContent = `${out.w} \u00d7 ${out.h} px \u00b7 ${supportsWebp ? 'WebP' : 'JPEG'}`;
  };

  const outputSize = () => {
    const { box, src, mode } = state;
    const cw = box.w * src.width;
    const ch = box.h * src.height;
    const k = Math.min(1, LIMITS[mode] / Math.max(cw, ch));
    return { w: Math.max(1, Math.round(cw * k)), h: Math.max(1, Math.round(ch * k)) };
  };

  const pressAspect = () => {
    for (const b of document.querySelectorAll('#cropper [data-crop-aspect]')) {
      const v = b.dataset.cropAspect;
      const a = v === 'free' ? null : Number(v);
      const same = a === null ? state.aspect === null : state.aspect !== null && (Math.abs(a - state.aspect) < 1e-3 || Math.abs(1 / a - state.aspect) < 1e-3);
      b.setAttribute('aria-pressed', String(same));
    }
  };

  const setAspect = (aspect) => {
    state.aspect = aspect;
    state.box = fullBox(aspect);
    pressAspect();
    drawBox();
  };

  const rotate = (dir) => {
    state.rot += dir;
    state.src = rotated();
    // Portrait cards turn into landscape ones: keep the preset, refit the box.
    state.box = fullBox(state.aspect);
    layout();
  };

  // Dragging: move the box, or resize from a corner keeping the aspect.
  const onDown = (event) => {
    if (!state || state.busy) return;
    const handle = event.target.closest('[data-h]');
    const box = event.target.closest('#cropper-box');
    if (!box) return;
    event.preventDefault();
    try {
      box.setPointerCapture(event.pointerId);
    } catch {
      // Synthetic or already released pointers can't be captured.
    }
    state.drag = {
      mode: handle ? handle.dataset.h : 'move',
      x: event.clientX,
      y: event.clientY,
      start: { ...state.box },
    };
  };

  const onMove = (event) => {
    const drag = state && state.drag;
    if (!drag) return;
    const { dw, dh, src } = state;
    const dx = (event.clientX - drag.x) / dw;
    const dy = (event.clientY - drag.y) / dh;
    const s = drag.start;
    const minW = MIN_BOX / dw;
    const minH = MIN_BOX / dh;
    if (drag.mode === 'move') {
      state.box = {
        ...s,
        x: Math.min(Math.max(0, s.x + dx), 1 - s.w),
        y: Math.min(Math.max(0, s.y + dy), 1 - s.h),
      };
    } else {
      const west = drag.mode.includes('w');
      const north = drag.mode.includes('n');
      // The fixed corner.
      const ax = west ? s.x + s.w : s.x;
      const ay = north ? s.y + s.h : s.y;
      let w = Math.max(minW, west ? s.w - dx : s.w + dx);
      let h = Math.max(minH, north ? s.h - dy : s.h + dy);
      w = Math.min(w, west ? ax : 1 - ax);
      h = Math.min(h, north ? ay : 1 - ay);
      if (state.aspect) {
        // Normalised height for this width at the aspect (in image pixels).
        const hFor = (ww) => (ww * src.width) / state.aspect / src.height;
        const wFor = (hh) => (hh * src.height * state.aspect) / src.width;
        if (hFor(w) > h) w = wFor(h);
        else h = hFor(w);
      }
      state.box = { x: west ? ax - w : ax, y: north ? ay - h : ay, w, h };
    }
    drawBox();
  };

  const onUp = () => {
    if (state) state.drag = null;
  };

  const encode = (canvas, type, quality) =>
    new Promise((resolve) => canvas.toBlob((blob) => resolve(blob), type, quality));

  const exportImage = async () => {
    const { box, src, mode } = state;
    const out = outputSize();
    const c = document.createElement('canvas');
    c.width = out.w;
    c.height = out.h;
    const g = c.getContext('2d');
    g.imageSmoothingQuality = 'high';
    g.fillStyle = '#fff'; // PNG transparency → white for JPEG
    g.fillRect(0, 0, out.w, out.h);
    g.drawImage(src, box.x * src.width, box.y * src.height, box.w * src.width, box.h * src.height, 0, 0, out.w, out.h);
    let quality = QUALITY[mode];
    for (let i = 0; i < 4; i++) {
      let blob = supportsWebp ? await encode(c, 'image/webp', quality) : null;
      if (!blob || blob.type !== 'image/webp') blob = await encode(c, 'image/jpeg', quality + 0.03);
      if (blob && blob.size <= MAX_BYTES) return blob;
      quality -= 0.15;
    }
    throw new Error('The image is too large even after compressing it.');
  };

  const upload = async (blob) => {
    const response = await fetch(state.url, {
      method: 'POST',
      body: blob,
      headers: { 'Content-Type': blob.type },
      credentials: 'same-origin',
    });
    if (response.status === 401 || response.status === 403) throw new Error('You can\u2019t upload here. Sign in again?');
    if (response.status === 413) throw new Error('The file is larger than 4 MB.');
    let result = null;
    try {
      result = await response.json();
    } catch {
      throw new Error('Upload failed, try again.');
    }
    if (!result.ok) throw new Error(result.message || 'Upload failed, try again.');
    return result.message || '';
  };

  const close = () => {
    const dialog = $('cropper');
    if (dialog.open) dialog.close();
    if (state && state.objectUrl) URL.revokeObjectURL(state.objectUrl);
    state = null;
  };

  const save = async () => {
    if (!state || state.busy) return;
    showError('');
    setBusy(true);
    try {
      const blob = state.pdf ? state.pdf : await exportImage();
      const message = await upload(blob);
      setBusy(false);
      close();
      const refresh = $('rooms-refresh');
      if (refresh) {
        refresh.value = message;
        refresh.click();
      }
    } catch (error) {
      setBusy(false);
      showError(error.message || String(error));
    }
  };

  const open = async (input, file) => {
    const dialog = $('cropper');
    if (!dialog) return;
    const mode = input.dataset.mode === 'doc' ? 'doc' : 'photo';
    state = { url: input.dataset.upload, mode, rot: 0, aspect: null, busy: false, pdf: null };
    $('cropper-title').textContent = input.dataset.title || 'Upload';
    $('cropper-info').textContent = '';
    showError('');
    setBusy(false);
    const isPdf = file.type === 'application/pdf' || /\.pdf$/i.test(file.name);
    $('cropper-image').hidden = isPdf;
    $('cropper-pdf').hidden = !isPdf;
    if (!dialog.open) dialog.showModal();
    if (isPdf) {
      $('cropper-pdf-name').textContent = file.name;
      $('cropper-info').textContent = `PDF \u00b7 ${fmtSize(file.size)}`;
      if (mode !== 'doc') return showError('Pick a photo, not a PDF.');
      if (file.size > MAX_BYTES) return showError('This PDF is larger than 4 MB. Compress it first, or upload photos of the pages.');
      state.pdf = file.slice(0, file.size, 'application/pdf');
      return;
    }
    if (!file.type.startsWith('image/') && file.type !== '') return showError('Pick a photo or a PDF.');
    try {
      const { img, url } = await loadImage(file);
      if (!state) return URL.revokeObjectURL(url);
      state.img = img;
      state.objectUrl = url;
      state.src = rotated();
      state.aspect = mode === 'photo' ? 1 : null;
      state.box = fullBox(state.aspect);
      pressAspect();
      layout();
    } catch (error) {
      showError(error.message);
      $('cropper-image').hidden = true;
      $('cropper-save').disabled = true;
    }
  };

  document.addEventListener('change', (event) => {
    const input = event.target;
    if (!(input instanceof HTMLInputElement) || input.type !== 'file' || !input.dataset.upload) return;
    const file = input.files && input.files[0];
    input.value = '';
    if (file) open(input, file);
  });

  const ready = () => {
    const dialog = $('cropper');
    if (!dialog) return;
    dialog.addEventListener('click', (event) => {
      const t = event.target;
      if (!state || state.busy) return;
      if (t.closest('#cropper-cancel')) return close();
      if (t.closest('#cropper-save')) return save();
      const rot = t.closest('[data-crop-rotate]');
      if (rot && state.src) return rotate(Number(rot.dataset.cropRotate));
      const aspect = t.closest('[data-crop-aspect]');
      if (aspect && state.src) {
        const v = aspect.dataset.cropAspect;
        let a = v === 'free' ? null : Number(v);
        // ID card / page presets follow the image's orientation.
        if (a && a !== 1 && state.src.height > state.src.width) a = 1 / a;
        return setAspect(a);
      }
      if (t.closest('[data-crop-reset]') && state.src) {
        state.aspect = null;
        state.box = fullBox(null);
        pressAspect();
        return drawBox();
      }
    });
    dialog.addEventListener('cancel', (event) => {
      if (state && state.busy) event.preventDefault();
      else close();
    });
    const box = $('cropper-box');
    box.addEventListener('pointerdown', onDown);
    box.addEventListener('pointermove', onMove);
    box.addEventListener('pointerup', onUp);
    box.addEventListener('pointercancel', onUp);
    window.addEventListener('resize', () => state && state.src && layout());
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', ready);
  else ready();
})();

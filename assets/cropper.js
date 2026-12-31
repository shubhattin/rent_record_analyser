// Photo / document upload with an in-app cropper (the file APIs, canvas
// encoding and pointer dragging are beyond the Topcoat runtime expressions).
//
// Any `<input type="file" data-upload="<url>" data-mode="photo|doc">`
// (rendered by `upload_button` in src/views/rooms/widgets.rs) opens the
// `#cropper` dialog when a file is picked:
// - Images: crop (move / resize the box, aspect presets), rotate, then resize
//   (photos ≤ 640 px, documents ≤ 2000 px on the long side) and encode as WebP
//   (JPEG, or else PNG, where the browser can't encode WebP). Every format the
//   browser can decode is accepted and converted; the type is read from the
//   file's first bytes because phones and file managers often report none.
// - PDFs (documents only): uploaded as they are, up to 4 MB.
// A `[data-camera-upload="<url>"]` button opens the same dialog on a live camera
// picture; the captured frame then goes through the cropper like a picked image.
// Without camera access from the page (no `getUserMedia`, e.g. plain http) it
// clicks the `[data-camera-fallback]` file input next to it instead.
// The result is POSTed to the url as the raw body. On success the dialog
// closes and `#rooms-refresh` is clicked with the server's message as its
// value, which shows a toast and re-renders the shards.
(() => {
  const MAX_BYTES = 4 * 1024 * 1024;
  const LIMITS = { photo: 640, doc: 2000 };
  const QUALITY = { photo: 0.82, doc: 0.8 };
  const MIN_BOX = 24; // px on screen
  const MAX_SIDE = 4096; // px, of the image being cropped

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

  // Shows one part of the dialog: 'image', 'pdf', 'camera', or null for just the
  // error and Cancel.
  const showView = (view, opts = {}) => {
    for (const name of ['image', 'pdf', 'camera']) $(`cropper-${name}`).hidden = name !== view;
    $('cropper-save').hidden = view !== 'image' && view !== 'pdf';
    $('cropper-retake').hidden = !state.fromCamera;
    const retry = $('cropper-retry');
    if (retry) retry.hidden = !opts.retry;
    const fallback = $('cropper-choose-file');
    if (fallback) fallback.hidden = !(opts.chooseFile && state.fallbackInput);
  };

  const IMAGE_NAME = /\.(jpe?g|jfif|png|webp|avif|gif|bmp|ico|svg|heic|heif|tiff?)$/i;

  // What the file really is, from its first bytes; SVG (text) and unrecognised
  // files fall back to the name and the reported type. `mime` is '' if unknown.
  const detectKind = async (file) => {
    let head = new Uint8Array();
    try {
      head = new Uint8Array(await file.slice(0, 16).arrayBuffer());
    } catch {
      // Unreadable: decoding it reports the error.
    }
    const text = String.fromCharCode(...head);
    const image = (mime, kind = 'image') => ({ mime, kind });
    if (text.startsWith('%PDF-')) return image('application/pdf', 'pdf');
    if (text.startsWith('\xff\xd8\xff')) return image('image/jpeg');
    if (text.startsWith('\x89PNG\r\n\x1a\n')) return image('image/png');
    if (text.startsWith('RIFF') && text.slice(8, 12) === 'WEBP') return image('image/webp');
    if (text.startsWith('GIF87a') || text.startsWith('GIF89a')) return image('image/gif');
    if (text.startsWith('BM')) return image('image/bmp');
    if (text.startsWith('\0\0\x01\0')) return image('image/x-icon');
    if (text.startsWith('II*\0') || text.startsWith('MM\0*')) return image('image/tiff', 'tiff');
    if (text.slice(4, 8) === 'ftyp') {
      const brand = text.slice(8, 12);
      if (['avif', 'avis'].includes(brand)) return image('image/avif');
      if (['heic', 'heix', 'heim', 'heis', 'hevc', 'hevx', 'mif1', 'msf1'].includes(brand)) return image('image/heic', 'heic');
    }
    const name = file.name || '';
    if (/\.svg$/i.test(name) || file.type === 'image/svg+xml') return image('image/svg+xml');
    if (/\.pdf$/i.test(name) || file.type === 'application/pdf') return image('application/pdf', 'pdf');
    // A type the browser may know and we don't, or an image by its name only.
    if (file.type.startsWith('image/') || file.type === '' || IMAGE_NAME.test(name)) return image('');
    return image('', 'other');
  };

  const decodeError = (file, kind) => {
    const name = file.name || '';
    if (kind === 'heic' || /\.(heic|heif)$/i.test(name)) {
      return 'HEIC/HEIF photos aren\u2019t supported by this browser. Use the Camera button, or export/share the photo as JPEG, PNG, or WebP.';
    }
    if (kind === 'tiff' || /\.tiff?$/i.test(name)) {
      return 'TIFF images aren\u2019t supported by this browser. Convert to JPEG, PNG, or WebP first.';
    }
    return 'This image couldn\u2019t be opened here. Try a JPEG, PNG, WebP, AVIF, GIF, or BMP image.';
  };

  // Pixel size of an <img>, canvas or ImageBitmap.
  const sizeOf = (img) => ({ w: img.naturalWidth || img.width, h: img.naturalHeight || img.height });

  const loadElement = (blob) =>
    new Promise((resolve, reject) => {
      const url = URL.createObjectURL(blob);
      const img = new Image();
      const fail = () => {
        URL.revokeObjectURL(url);
        reject(new Error('decode'));
      };
      // An SVG without a size of its own loads as 0 × 0 in some browsers.
      img.onload = () => (img.naturalWidth && img.naturalHeight ? resolve({ img, url }) : fail());
      img.onerror = fail;
      img.src = url;
    });

  const loadBitmap = async (blob) => {
    const bitmap = await createImageBitmap(blob);
    try {
      const { w, h } = sizeOf(bitmap);
      const k = Math.min(1, MAX_SIDE / Math.max(w, h));
      const c = document.createElement('canvas');
      c.width = Math.max(1, Math.round(w * k));
      c.height = Math.max(1, Math.round(h * k));
      c.getContext('2d').drawImage(bitmap, 0, 0, c.width, c.height);
      return { img: c, url: null };
    } finally {
      bitmap.close();
    }
  };

  // Decodes the file to `{ img, url }`: an <img> and its object url, or a canvas.
  const loadImage = async (file, detected) => {
    // Some browsers won't decode a blob whose type is missing or wrong.
    const { mime, kind } = detected;
    const blob = mime && file.type !== mime ? new Blob([file], { type: mime }) : file;
    try {
      return await loadElement(blob);
    } catch {
      // Try the other decoder.
    }
    try {
      if (typeof createImageBitmap === 'function') return await loadBitmap(blob);
    } catch {
      // Neither can open it.
    }
    throw new Error(decodeError(file, kind));
  };

  // The image turned by `rot` quarter turns, capped so huge photos stay fast.
  const rotated = () => {
    const { img, rot } = state;
    const size = sizeOf(img);
    const k = Math.min(1, MAX_SIDE / Math.max(size.w, size.h));
    const w = Math.max(1, Math.round(size.w * k));
    const h = Math.max(1, Math.round(size.h * k));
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

  // WebP, else JPEG, else PNG: the first the browser really encodes. Browsers
  // answer with a PNG for types they can't encode, so check what came back.
  const encodeImage = async (canvas, quality) => {
    const tries = [['image/jpeg', quality + 0.03], ['image/png', undefined]];
    if (supportsWebp) tries.unshift(['image/webp', quality]);
    for (const [type, q] of tries) {
      const blob = await encode(canvas, type, q);
      if (!blob || !blob.size) continue;
      const mime = blob.type || (await detectKind(blob)).mime;
      if (mime === type) return { blob, mime };
    }
    return null;
  };

  // The cropped image as `{ blob, mime }`.
  const exportImage = async () => {
    const { box, src, mode } = state;
    const out = outputSize();
    const c = document.createElement('canvas');
    c.width = out.w;
    c.height = out.h;
    const g = c.getContext('2d');
    g.imageSmoothingQuality = 'high';
    g.fillStyle = '#fff'; // transparency → white, JPEG has none
    g.fillRect(0, 0, out.w, out.h);
    g.drawImage(src, box.x * src.width, box.y * src.height, box.w * src.width, box.h * src.height, 0, 0, out.w, out.h);
    let quality = QUALITY[mode];
    for (let i = 0; i < 4; i++) {
      const encoded = await encodeImage(c, quality);
      if (!encoded) throw new Error('This browser couldn\u2019t convert the image. Try another browser.');
      if (encoded.blob.size <= MAX_BYTES) return encoded;
      if (encoded.mime === 'image/png') break; // PNG is lossless, so retrying won't shrink it
      quality -= 0.15;
    }
    throw new Error('The image is too large even after compressing it.');
  };

  const upload = async (blob, mime) => {
    const response = await fetch(state.url, {
      method: 'POST',
      body: blob,
      headers: { 'Content-Type': mime },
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

  const dropImage = () => {
    if (state.objectUrl) URL.revokeObjectURL(state.objectUrl);
    Object.assign(state, { objectUrl: null, img: null, src: null, rot: 0, drag: null });
  };

  const stopTracks = (stream) => stream.getTracks().forEach((track) => track.stop());

  const stopCamera = () => {
    if (!state) return;
    state.request += 1; // a camera still being opened is dropped when it arrives
    if (state.stream) stopTracks(state.stream);
    state.stream = null;
    $('cropper-video').srcObject = null;
  };

  const close = () => {
    stopCamera();
    const dialog = $('cropper');
    if (dialog.open) dialog.close();
    if (state) dropImage();
    state = null;
  };

  const save = async () => {
    if (!state || state.busy) return;
    showError('');
    setBusy(true);
    try {
      const { blob, mime } = state.pdf ? { blob: state.pdf, mime: 'application/pdf' } : await exportImage();
      const message = await upload(blob, mime);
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

  // Resets the dialog for the clicked button or file input, and opens it.
  const begin = (el, url, view) => {
    if (state) close();
    const mode = el.dataset.mode === 'doc' ? 'doc' : 'photo';
    state = {
      url,
      mode,
      rot: 0,
      aspect: null,
      busy: false,
      pdf: null,
      fromCamera: view === 'camera',
      facingMode: mode === 'doc' ? 'environment' : 'user',
      fallbackInput: view === 'camera' && el.parentElement
        ? el.parentElement.querySelector('[data-camera-fallback]')
        : null,
      stream: null,
      request: 0,
    };
    $('cropper-title').textContent = el.dataset.title || 'Upload';
    $('cropper-info').textContent = '';
    showError('');
    setBusy(false);
    showView(view);
    const dialog = $('cropper');
    if (!dialog.open) dialog.showModal();
  };

  // Loads a picked or captured image (`detected` by `detectKind`) into the cropper.
  const cropImage = async (file, detected) => {
    const session = state;
    showView('image');
    try {
      const { img, url } = await loadImage(file, detected);
      if (state !== session) {
        if (url) URL.revokeObjectURL(url);
        return;
      }
      state.img = img;
      state.objectUrl = url;
      state.src = rotated();
      state.aspect = state.mode === 'photo' ? 1 : null;
      state.box = fullBox(state.aspect);
      pressAspect();
      layout();
    } catch (error) {
      if (state !== session) return;
      showError(error.message);
      showView(null);
    }
  };

  const open = async (input, file) => {
    if (!$('cropper')) return;
    const detected = await detectKind(file);
    const isPdf = detected.kind === 'pdf';
    begin(input, input.dataset.upload, isPdf ? 'pdf' : 'image');
    if (isPdf) {
      $('cropper-pdf-name').textContent = file.name;
      $('cropper-info').textContent = `PDF \u00b7 ${fmtSize(file.size)}`;
      if (state.mode !== 'doc') return showError('Pick a photo, not a PDF.');
      if (file.size > MAX_BYTES) return showError('This PDF is larger than 4 MB. Compress it first, or upload photos of the pages.');
      state.pdf = file.slice(0, file.size, 'application/pdf');
      return;
    }
    if (detected.kind === 'other') {
      showView(null);
      return showError(state.mode === 'doc' ? 'Pick a photo or a PDF.' : 'Pick a photo.');
    }
    await cropImage(file, detected);
  };

  const requestCamera = async (facingMode) => {
    try {
      return await navigator.mediaDevices.getUserMedia({
        video: { facingMode: { ideal: facingMode }, width: { ideal: 1920 }, height: { ideal: 1080 } },
        audio: false,
      });
    } catch (error) {
      if (error.name !== 'OverconstrainedError') throw error;
      return navigator.mediaDevices.getUserMedia({ video: true, audio: false });
    }
  };

  const cameraError = (error) => {
    switch (error.name) {
      case 'NotAllowedError':
      case 'PermissionDeniedError':
        return 'Camera permission was denied. Allow camera access or choose a file instead.';
      case 'NotFoundError':
      case 'NotReadableError':
        return 'No camera available. Choose a file instead.';
      default:
        return `The camera could not be started (${error.message || error.name}). Choose a file instead.`;
    }
  };

  // Shows the live picture of the `state.facingMode` camera. Closing the dialog or
  // flipping again while the browser still asks for permission drops this request.
  const startCamera = async () => {
    stopCamera();
    const session = state;
    const request = state.request;
    const stale = () => state !== session || state.request !== request;
    showError('');
    showView('camera');
    $('cropper-info').textContent = 'Camera';
    $('cropper-snap').disabled = true; // until there is a picture
    try {
      const stream = await requestCamera(state.facingMode);
      if (stale()) return stopTracks(stream);
      state.stream = stream;
      const video = $('cropper-video');
      video.srcObject = stream;
      await video.play();
      if (!stale()) $('cropper-snap').disabled = false;
    } catch (error) {
      if (stale()) return;
      stopCamera();
      showView(null, { chooseFile: true });
      showError(cameraError(error));
    }
  };

  const openCamera = (btn) => {
    if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
      const input = btn.parentElement.querySelector('[data-camera-fallback]');
      if (input) input.click();
      return;
    }
    if (!$('cropper')) return;
    begin(btn, btn.dataset.cameraUpload, 'camera');
    startCamera();
  };

  const flipCamera = () => {
    state.facingMode = state.facingMode === 'user' ? 'environment' : 'user';
    startCamera();
  };

  const retake = () => {
    dropImage();
    startCamera();
  };

  const snap = async () => {
    const video = $('cropper-video');
    if (!state.stream || !video.videoWidth) return;
    const c = document.createElement('canvas');
    c.width = video.videoWidth;
    c.height = video.videoHeight;
    c.getContext('2d').drawImage(video, 0, 0);
    stopCamera();
    const session = state;
    const request = state.request;
    const blob = await encode(c, 'image/jpeg', 0.95);
    if (state !== session || state.request !== request) return; // closed or flipped
    if (blob) return cropImage(blob, await detectKind(blob));
    showView(null);
    showError('The photo could not be taken. Try again.');
  };

  document.addEventListener('change', (event) => {
    const input = event.target;
    if (!(input instanceof HTMLInputElement) || input.type !== 'file' || !input.dataset.upload) return;
    const file = input.files && input.files[0];
    input.value = '';
    if (file) open(input, file);
  });

  document.addEventListener('click', (event) => {
    const btn = event.target instanceof Element && event.target.closest('[data-camera-upload]');
    if (btn) openCamera(btn);
  });

  // Never leave the camera on behind a left or backgrounded page.
  window.addEventListener('pagehide', () => state && state.stream && close());
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden || !state || !state.stream) return;
    stopCamera();
    showView(null, { retry: true, chooseFile: true });
    showError('Camera paused while the app was in the background.');
  });

  const ready = () => {
    const dialog = $('cropper');
    if (!dialog) return;
    dialog.addEventListener('click', (event) => {
      const t = event.target;
      if (!state || state.busy) return;
      if (t.closest('#cropper-cancel')) return close();
      if (t.closest('#cropper-save')) return save();
      if (t.closest('#cropper-flip')) return flipCamera();
      if (t.closest('#cropper-snap')) return snap();
      if (t.closest('#cropper-retake')) return retake();
      if (t.closest('#cropper-retry')) return startCamera();
      if (t.closest('#cropper-choose-file')) {
        const input = state.fallbackInput;
        close();
        if (input) input.click();
        return;
      }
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

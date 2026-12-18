// One canvas per home page. All coordinates below use CSS pixels.
(() => {
  const shapes = Object.create(null);
  window.registerBinaryScene = (name, shape) => { shapes[name] = shape; };
  const canvas = document.getElementById('binary-art');
  let timer = 0, scene, lastSize = '', ctx, atlas, bits, base, previous;
  let cols, rows, pitch, step, unit, scale, centerY, clock = 0, last = 0;
  const glyphs = document.createElement('canvas');
  const tau = 2 * Math.PI;

  function prepare() {
    const w = canvas.clientWidth, h = canvas.clientHeight;
    if (!w || !h || !scene) return false;
    const dpr = Math.min(devicePixelRatio || 1, 2);
    const size = [w,h,dpr,scene].join('/');
    if (size === lastSize) return true;
    lastSize = size;
    // Limit work on large screens. Render digits once, then copy atlas cells.
    const target = Math.min(w / 212, h / 112);
    pitch = Math.ceil(Math.max(3.7, target, w / 272, h / 124) * dpr);
    step = Math.round(pitch * 1.36);
    cols = Math.max(1, Math.floor(w * dpr / pitch));
    rows = Math.max(1, Math.floor(h * dpr / step));
    canvas.width = cols * pitch;
    canvas.height = rows * step;
    ctx = canvas.getContext('2d', {alpha:false});
    glyphs.width = 32 * pitch;
    glyphs.height = step;
    atlas = glyphs.getContext('2d', {alpha:false});
    atlas.fillStyle = '#000';
    atlas.fillRect(0,0,glyphs.width,glyphs.height);
    atlas.font = 'bold ' + Math.round(pitch * 1.55) + 'px Consolas, monospace';
    atlas.textBaseline = 'middle';
    atlas.textAlign = 'center';
    for (let i=0; i<32; ++i) {
      const tone = (i >> 1) / 15;
      atlas.fillStyle = scene === 'eye' && i >= 24
        ? 'rgb(255 216 137)' : 'rgb(238 240 244 / ' + tone + ')';
      atlas.fillText(String(i & 1), (i+.5)*pitch, step*.53);
    }
    const span = canvas.width / shapes[scene].aspect;
    // Keep the gap, the wheel and the eyes clear of the search field.
    unit = scene === 'mask' ? Math.min(span, canvas.height * .97)
      : Math.min(span, canvas.height * .88);
    centerY = scene === 'mask' ? .53*canvas.height
      : Math.min(.62*canvas.height, canvas.height - unit * .435);
    scale = 1 / unit;
    bits = new Uint8Array(rows * cols);
    base = new Uint8Array(bits.length);
    previous = new Uint8Array(bits.length);
    for (let j=0, k=0; j<rows; ++j) {
      const y = ((j+.5)*step-centerY)*scale;
      for (let i=0; i<cols; ++i,++k) {
        const x = ((i+.5)*pitch-canvas.width/2)*scale;
        const v = shapes[scene].tone(scene === 'creation' ? Math.max(-1.499,Math.min(1.499,x)) : x,y);
        base[k] = v;
        bits[k] = Math.random() < (scene === 'mask' ? (v > 5 ? .88 : .12) : .5);
      }
    }
    return true;
  }

  function paint(animate) {
    if (!prepare()) return;
    const shape = shapes[scene];
    const time = animate ? clock : 0;
    const closed = shape.blink ? shape.blink(time) : 0;
    const offset = scene === 'eye' ? .39*Math.sin(tau*time/4.4) : 0;
    // Each opaque tile overwrites the previous glyph, including the black tile.
    for (let j=0, k=0; j<rows; ++j) {
      const y = ((j+.5)*step-centerY)*scale;
      for (let i=0; i<cols; ++i,++k) {
        const x = ((i+.5)*pitch-canvas.width/2)*scale;
        let value = base[k];
        if (scene === 'eye') {
          // Clip the moving wheel to the animated eyelids in world coordinates.
          const pupil = Math.abs(x-offset) <= .345 ? shape.overlay(x-offset,y,time) : undefined;
          if (closed || pupil !== undefined) value = shape.tone(x,y,closed,pupil);
        } else if (shape.overlay && Math.abs(x)<.13) {
          value = shape.overlay(x,y,time,value);
        }
        if (!value && !previous[k]) continue;
        if (animate && Math.random() < .08) bits[k] ^= 1;
        const bit = !value || (scene === 'mask' && value < 4) ? 0 : bits[k];
        const tile = value*2+bit;
        if (tile === previous[k]) continue;
        previous[k] = tile;
        ctx.drawImage(glyphs,tile*pitch,0,pitch,step,i*pitch,j*step,pitch,step);
      }
    }
  }

  function tick() {
    timer = 0;
    if (document.hidden || !scene || reduced.matches || gameModeActive || !motionToggle.checked) return;
    const now = performance.now();
    clock += Math.min(100,now-last)/1000;
    last = now;
    paint(true);
    timer = setTimeout(tick, Math.max(1,50-(performance.now()-now)));
  }

  function stop() { clearTimeout(timer); timer = 0; }
  function sync() {
    stop();
    scene = prefs.get('decor') !== '0' && shapes[sceneSelect.value] ? sceneSelect.value : '';
    root.classList.toggle('binary-scene', !!scene);
    canvas.hidden = !scene;
    if (!scene || document.hidden) return;
    if (gameModeActive || reduced.matches || !motionToggle.checked) paint(false);
    else { last = performance.now(); tick(); }
  }
  window.addEventListener('mayersttlyappearance',sync);
  window.addEventListener('pageshow',sync);
  window.addEventListener('pagehide',stop);
  // home.js dispatches mayersttlyappearance on visibility and motion changes.
  new ResizeObserver(sync).observe(canvas);
  document.addEventListener('DOMContentLoaded',sync,{once:true});
})();

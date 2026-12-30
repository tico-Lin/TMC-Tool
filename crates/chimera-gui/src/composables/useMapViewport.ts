import { ref, type Ref } from 'vue';

export interface KeyDownActions {
    onSpace: () => void;
    onOrigin: () => void;
    onToggleRuler: () => void;
    onEscape: () => void;
    onZoomOrPan: (delayMs: number) => void;
}

export interface UseMapViewportOptions {
    canvasRef: Ref<HTMLCanvasElement | null>;
    onRequestRender: () => void;
    onBoundsChanged: (delayMs?: number) => void;
}

const MIN_ZOOM = 0.04;
const MAX_ZOOM = 4.0;
const DEFAULT_ZOOM = 0.5;

export function useMapViewport(options: UseMapViewportOptions) {
    const { canvasRef, onRequestRender, onBoundsChanged } = options;

    const camX = ref<number>(0);
    const camZ = ref<number>(0);
    const zoom = ref<number>(DEFAULT_ZOOM); // pixels per block
    const cssWidth = ref<number>(800);
    const cssHeight = ref<number>(600);

    const mouseX = ref<number>(0);
    const mouseZ = ref<number>(0);
    const isHovering = ref<boolean>(false);
    const isDragging = ref<boolean>(false);

    let dragStartX = 0;
    let dragStartY = 0;
    let initCamX = 0;
    let initCamZ = 0;
    let resizeObserver: ResizeObserver | null = null;
    let keydownListener: ((e: KeyboardEvent) => void) | null = null;

    // Convert internal CSS canvas coordinates to block coordinates
    function canvasToBlock(cx: number, cy: number): [number, number] {
        const bx = Math.round(camX.value + (cx - cssWidth.value / 2) / zoom.value);
        const bz = Math.round(camZ.value + (cy - cssHeight.value / 2) / zoom.value);
        return [bx, bz];
    }

    // Convert browser client mouse coordinates (e.clientX, e.clientY) to block coordinates
    function clientToBlock(clientX: number, clientY: number): [number, number] {
        if (!canvasRef.value) return [0, 0];
        const rect = canvasRef.value.getBoundingClientRect();
        return canvasToBlock(clientX - rect.left, clientY - rect.top);
    }

    // Convert block coords to internal CSS canvas coords
    function blockToScreen(bx: number, bz: number): [number, number] {
        const sx = cssWidth.value / 2 + (bx - camX.value) * zoom.value;
        const sy = cssHeight.value / 2 + (bz - camZ.value) * zoom.value;
        return [sx, sy];
    }

    function setCenter(x: number, z: number, fetchImmediate = true) {
        camX.value = x;
        camZ.value = z;
        onRequestRender();
        if (fetchImmediate) {
            onBoundsChanged(0);
        }
    }

    function zoomBy(factor: number) {
        zoom.value = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom.value * factor));
        onRequestRender();
        onBoundsChanged(250);
    }

    function resetZoom() {
        zoom.value = DEFAULT_ZOOM;
        onRequestRender();
        onBoundsChanged(250);
    }

    function startDrag(clientX: number, clientY: number) {
        isDragging.value = true;
        dragStartX = clientX;
        dragStartY = clientY;
        initCamX = camX.value;
        initCamZ = camZ.value;
    }

    function updateMouse(clientX: number, clientY: number): { bx: number; bz: number; dragged: boolean } {
        const [bx, bz] = clientToBlock(clientX, clientY);
        mouseX.value = bx;
        mouseZ.value = bz;
        isHovering.value = true;

        if (!isDragging.value) {
            return { bx, bz, dragged: false };
        }

        const dx = (clientX - dragStartX) / zoom.value;
        const dz = (clientY - dragStartY) / zoom.value;
        camX.value = Math.round(initCamX - dx);
        camZ.value = Math.round(initCamZ - dz);
        onRequestRender();
        onBoundsChanged(300);
        return { bx, bz, dragged: true };
    }

    function endDrag(): boolean {
        if (!isDragging.value) return false;
        isDragging.value = false;
        onBoundsChanged(0);
        return true;
    }

    function onWheel(e: WheelEvent) {
        e.preventDefault();
        if (!canvasRef.value) return;

        const factor = e.deltaY < 0 ? 1.15 : 0.85;
        const newZoom = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom.value * factor));

        const rect = canvasRef.value.getBoundingClientRect();
        const mx = e.clientX - rect.left - cssWidth.value / 2;
        const my = e.clientY - rect.top - cssHeight.value / 2;

        const bx = camX.value + mx / zoom.value;
        const bz = camZ.value + my / zoom.value;

        zoom.value = newZoom;
        camX.value = Math.round(bx - mx / newZoom);
        camZ.value = Math.round(bz - my / newZoom);

        onRequestRender();
        onBoundsChanged(250);
    }

    function resizeCanvas() {
        if (!canvasRef.value) return;
        const parent = canvasRef.value.parentElement;
        if (!parent) return;

        const w = parent.clientWidth;
        const h = parent.clientHeight;
        if (w <= 0 || h <= 0) return;

        const dpr = window.devicePixelRatio || 1;
        cssWidth.value = w;
        cssHeight.value = h;
        const targetW = Math.round(w * dpr);
        const targetH = Math.round(h * dpr);

        if (canvasRef.value.width !== targetW || canvasRef.value.height !== targetH) {
            canvasRef.value.width = targetW;
            canvasRef.value.height = targetH;
            onRequestRender();
            onBoundsChanged(0);
        }
    }

    function handleKeyDown(e: KeyboardEvent, actions: KeyDownActions) {
        const targetTag = (e.target as HTMLElement)?.tagName;
        if (['INPUT', 'SELECT', 'TEXTAREA'].includes(targetTag)) return;

        const step = Math.max(30, Math.round(150 / zoom.value));
        switch (e.key) {
            case 'w':
            case 'W':
            case 'ArrowUp':
                camZ.value -= step;
                onRequestRender();
                actions.onZoomOrPan(200);
                break;
            case 's':
            case 'S':
            case 'ArrowDown':
                camZ.value += step;
                onRequestRender();
                actions.onZoomOrPan(200);
                break;
            case 'a':
            case 'A':
            case 'ArrowLeft':
                camX.value -= step;
                onRequestRender();
                actions.onZoomOrPan(200);
                break;
            case 'd':
            case 'D':
            case 'ArrowRight':
                camX.value += step;
                onRequestRender();
                actions.onZoomOrPan(200);
                break;
            case '+':
            case '=':
                zoom.value = Math.min(MAX_ZOOM, zoom.value * 1.25);
                onRequestRender();
                actions.onZoomOrPan(250);
                break;
            case '-':
            case '_':
                zoom.value = Math.max(MIN_ZOOM, zoom.value * 0.8);
                onRequestRender();
                actions.onZoomOrPan(250);
                break;
            case ' ':
                e.preventDefault();
                actions.onSpace();
                break;
            case 'o':
            case 'O':
                actions.onOrigin();
                break;
            case 'r':
            case 'R':
                actions.onToggleRuler();
                break;
            case 'Escape':
                actions.onEscape();
                break;
        }
    }

    function setupViewport(actions: KeyDownActions) {
        resizeCanvas();
        if (canvasRef.value?.parentElement) {
            resizeObserver = new ResizeObserver(() => resizeCanvas());
            resizeObserver.observe(canvasRef.value.parentElement);
        }
        keydownListener = (e: KeyboardEvent) => handleKeyDown(e, actions);
        window.addEventListener('resize', resizeCanvas);
        window.addEventListener('keydown', keydownListener);
    }

    function teardownViewport() {
        window.removeEventListener('resize', resizeCanvas);
        if (keydownListener) {
            window.removeEventListener('keydown', keydownListener);
            keydownListener = null;
        }
        if (resizeObserver) {
            resizeObserver.disconnect();
            resizeObserver = null;
        }
    }

    return {
        camX,
        camZ,
        zoom,
        cssWidth,
        cssHeight,
        mouseX,
        mouseZ,
        isHovering,
        isDragging,
        canvasToBlock,
        clientToBlock,
        blockToScreen,
        setCenter,
        zoomBy,
        resetZoom,
        startDrag,
        updateMouse,
        endDrag,
        onWheel,
        resizeCanvas,
        setupViewport,
        teardownViewport,
    };
}

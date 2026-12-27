#include <windows.h>
#include <d2d1.h>

struct Presenter {
    ID2D1Factory* factory;
    ID2D1DCRenderTarget* target;
    ID2D1Bitmap* image;
    UINT width;
    UINT height;
};

static void reset_target(Presenter* state) {
    if (state->image) state->image->Release();
    if (state->target) state->target->Release();
    state->image = nullptr;
    state->target = nullptr;
}

extern "C" void* mobsync_presenter_create() {
    auto state = static_cast<Presenter*>(HeapAlloc(GetProcessHeap(), HEAP_ZERO_MEMORY, sizeof(Presenter)));
    if (!state) return nullptr;
    if (FAILED(D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED,
            __uuidof(ID2D1Factory), nullptr, reinterpret_cast<void**>(&state->factory)))) {
        HeapFree(GetProcessHeap(), 0, state);
        return nullptr;
    }
    return state;
}

extern "C" void mobsync_presenter_destroy(void* handle) {
    auto state = static_cast<Presenter*>(handle);
    reset_target(state);
    state->factory->Release();
    HeapFree(GetProcessHeap(), 0, state);
}

extern "C" int mobsync_presenter_draw(void* handle, HDC dc, const RECT* dirty,
                                       const void* pixels, UINT width, UINT height, UINT stride) {
    auto state = static_cast<Presenter*>(handle);
    const auto format = D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_IGNORE);
    if (!state->target) {
        const auto props = D2D1::RenderTargetProperties(D2D1_RENDER_TARGET_TYPE_HARDWARE, format, 96.0f, 96.0f);
        if (FAILED(state->factory->CreateDCRenderTarget(&props, &state->target))) return 0;
    }
    if (FAILED(state->target->BindDC(dc, dirty))) {
        reset_target(state);
        return 0;
    }
    if (!state->image || state->width != width || state->height != height) {
        if (state->image) state->image->Release();
        state->image = nullptr;
        const auto props = D2D1::BitmapProperties(format, 96.0f, 96.0f);
        if (FAILED(state->target->CreateBitmap(D2D1::SizeU(width, height), nullptr, 0, &props, &state->image))) return 0;
        state->width = width;
        state->height = height;
    }
    const auto update = D2D1::RectU(dirty->left, dirty->top, dirty->right, dirty->bottom);
    const auto start = static_cast<const BYTE*>(pixels) + stride * dirty->top + 4 * dirty->left;
    if (FAILED(state->image->CopyFromMemory(&update, start, stride))) {
        reset_target(state);
        return 0;
    }
    const auto source = D2D1::RectF(static_cast<float>(dirty->left), static_cast<float>(dirty->top),
        static_cast<float>(dirty->right), static_cast<float>(dirty->bottom));
    const auto destination = D2D1::RectF(0.0f, 0.0f, static_cast<float>(dirty->right-dirty->left),
        static_cast<float>(dirty->bottom-dirty->top));
    state->target->BeginDraw();
    state->target->DrawBitmap(state->image, &destination, 1.0f, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, &source);
    const HRESULT result = state->target->EndDraw();
    if (FAILED(result)) reset_target(state);
    return SUCCEEDED(result);
}

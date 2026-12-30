use super::*;
use windows_sys::Win32::UI::Controls::{
    MEASUREITEMSTRUCT, ODS_CHECKED, ODS_DISABLED, ODS_GRAYED, ODS_SELECTED,
};

struct Item {
    text: String,
    sub: bool,
    divider: bool,
    width: u32,
}

thread_local! { static ITEMS: RefCell<Vec<Item>> = const { RefCell::new(Vec::new()) }; }

unsafe fn style(menu: HMENU, brush: HBRUSH, dc: HDC) {
    let info = MENUINFO {
        cbSize: size_of::<MENUINFO>() as u32,
        fMask: MIM_BACKGROUND,
        hbrBack: brush,
        ..Default::default()
    };
    SetMenuInfo(menu, &info);
    let mut buf = [0u16; 512];
    for pos in 0..GetMenuItemCount(menu).max(0) as u32 {
        let mut data = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_STRING | MIIM_SUBMENU | MIIM_STATE,
            dwTypeData: buf.as_mut_ptr(),
            cch: buf.len() as u32,
            ..Default::default()
        };
        if GetMenuItemInfoW(menu, pos, 1, &mut data) == 0 {
            continue;
        }
        let sub = !data.hSubMenu.is_null();
        if sub {
            style(data.hSubMenu, brush, dc);
        }
        let divider = data.fType & MFT_SEPARATOR != 0;
        let mut extent = SIZE::default();
        GetTextExtentPoint32W(dc, buf.as_ptr(), data.cch as i32, &mut extent);
        let item = Item {
            text: String::from_utf16_lossy(&buf[..data.cch as usize]),
            sub,
            divider,
            width: (extent.cx + 58).clamp(168, 520) as u32,
        };
        data.dwItemData = ITEMS.with_borrow_mut(|items| {
            items.push(item);
            items.len()
        });
        data.fMask = MIIM_DATA | MIIM_FTYPE | MIIM_STATE;
        data.fType = MFT_OWNERDRAW;
        if divider {
            data.fState |= MFS_DISABLED;
        }
        SetMenuItemInfoW(menu, pos, 1, &data);
    }
}

pub unsafe fn show(h: HWND, menu: HMENU, x: i32, y: i32, flags: u32) -> i32 {
    let mark = ITEMS.with_borrow(Vec::len);
    let brush = CreateSolidBrush(color(WHITE));
    let dc = GetDC(h);
    let font = CreateFontW(-15, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI"));
    let old = SelectObject(dc, font);
    style(menu, brush, dc);
    SelectObject(dc, old);
    DeleteObject(font);
    ReleaseDC(h, dc);
    let choice = TrackPopupMenu(menu, flags | TPM_RETURNCMD, x, y, 0, h, null());
    DestroyMenu(menu);
    DeleteObject(brush);
    ITEMS.with_borrow_mut(|items| items.truncate(mark));
    choice
}

pub unsafe fn measure(lp: LPARAM) -> LRESULT {
    let d = &mut *(lp as *mut MEASUREITEMSTRUCT);
    ITEMS.with_borrow(|items| {
        let Some(row) = items.get(d.itemData.wrapping_sub(1)) else {
            return 0;
        };
        d.itemWidth = row.width;
        d.itemHeight = if row.divider { 9 } else { 32 };
        1
    })
}

pub unsafe fn draw(d: &DRAWITEMSTRUCT) -> LRESULT {
    ITEMS.with_borrow(|items| {
        let Some(row) = items.get(d.itemData.wrapping_sub(1)) else {
            return 0;
        };
        let r = d.rcItem;
        let dc = d.hDC;
        let disabled = d.itemState & (ODS_DISABLED | ODS_GRAYED) != 0;
        let active = !disabled && d.itemState & ODS_SELECTED != 0;
        panel(dc, r, WHITE, 0);
        if row.divider {
            panel(
                dc,
                rect(r.left + 10, r.top + 4, r.right - r.left - 20, 1),
                0xf2f2e9,
                0,
            );
            return 1;
        }
        if active {
            panel(
                dc,
                rect(r.left + 3, r.top + 1, r.right - r.left - 6, 30),
                0xf2f2e9,
                8,
            );
        }
        let fg = if disabled {
            MUTED
        } else if active {
            TEAL
        } else {
            INK
        };
        if d.itemState & ODS_CHECKED != 0 {
            label(
                dc,
                rect(r.left + 2, r.top, 24, 32),
                "✓",
                16,
                true,
                TEAL,
                true,
            );
        }
        let mut text = r;
        text.left += 28;
        text.right -= if row.sub { 26 } else { 10 };
        let font = CreateFontW(-15, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI"));
        let old = SelectObject(dc, font);
        SetBkMode(dc, 1);
        SetTextColor(dc, color(fg));
        DrawTextW(
            dc,
            wide(&row.text).as_ptr(),
            -1,
            &mut text,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(dc, old);
        DeleteObject(font);
        1
    })
}

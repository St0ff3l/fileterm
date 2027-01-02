"""Capture FileTerm renderer dialog previews with local synthetic fixtures."""

import json
import os
import shutil
import sys
from pathlib import Path

from playwright.sync_api import TimeoutError as PlaywrightTimeoutError
from playwright.sync_api import sync_playwright


config = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
base = config["base"]
preview_dir = Path(config["previewDir"])
inventory = config["captureInventory"]
full_inventory = config["inventory"]
partial = config["partial"]
titles = config["titles"]
capture_targets = config["captureTargets"]
metrics = []
errors = []
file_menu_scenes = {"workspace-file-menu", "workspace-file-archive", "workspace-file-upload"}
wide_cases = {
    "settings",
    "settings-file-icons",
    "settings-file-icons-open",
    "settings-file-icons-vcs-open",
    "settings-file-icons-swapped",
    "settings-local-terminal",
    "settings-security",
    "settings-sync",
    "settings-sync-s3-custom",
    "settings-sync-conflict",
    "settings-sync-s3-busy",
    "settings-sync-s3-r2",
    "settings-sync-s3-bitiful",

    "settings-sync-password",
    "settings-agent",
    "settings-updates",
    "settings-update-route-remove",
    "settings-ai",
    "settings-ai-actions",
    "settings-ai-auto",
    "settings-ai-budget",
    "settings-ai-clear",
    "settings-ai-testing",
    "settings-ai-delete",
    "settings-ai-deleting",
    "settings-security-remove",
    "settings-security-remove-busy",
    "settings-security-remove-failed",
    "settings-security-reset",
    "settings-security-reset-busy",
    "settings-security-reset-failed",
    "settings-security-actions",
}


def viewport_for(case_id):
    if case_id == "command-draft-no-cr":
        return {"width": 860, "height": 680}
    if case_id == "dropdown-last-visible":
        return {"width": 360, "height": 440}
    if case_id.startswith("security-lock-"):
        return {"width": 1280, "height": 820}
    if case_id.startswith("ssh-login"):
        return {"width": 400, "height": 480} if case_id.endswith("-narrow") else {"width": 704, "height": 880}

    if case_id.startswith("connection-import"):
        return {"width": 600 if case_id.endswith("-narrow") else 1040, "height": 680}
    if case_id in {"command-manager", "connection-manager"} or case_id.startswith("manage-"):
        return {"width": 1040, "height": 680}
    if case_id.startswith("auth-"):
        return {"width": 660 if case_id.endswith("-narrow") else 860, "height": 680}
    if case_id.startswith("profile-") or case_id in {"connection-saved", "connection-test-error", "connection-confirmation-timeout", "connection-svn", "connection-svn-edit"}:
        return {"width": 860, "height": 680}
    if case_id.startswith(("home-", "tool-", "tasks-")):
        return {"width": 1280, "height": 820}
    if case_id.startswith("server-"):
        return {"width": 1280, "height": 756}
    if case_id in file_menu_scenes:
        return {"width": 1280, "height": 744}
    if case_id.startswith(("workspace-", "version-")):
        return {"width": 1608 if case_id == "workspace-ai" else 1280, "height": 720}
    if case_id.startswith("file-editor"):
        return {"width": 1200, "height": 800}
    if case_id == "ai-composer":
        return {"width": 1200, "height": 700}
    if case_id == "settings-sync-conflict":
        return {"width": 1040, "height": 680}
    if case_id in wide_cases or case_id.startswith("settings-agent-"):
        return {"width": 1440, "height": 760}
    if case_id.startswith(("tools-tmux-attach", "tools-containers-auth-")):
        return {"width": 1120, "height": 720}
    if case_id.startswith(("process-", "sockets-")):
        return {"width": 560 if case_id.endswith("-narrow") else 1120, "height": 720}
    if case_id in {"network-toolbar", "network-toolbar-hover"}:
        return {"width": 1120, "height": 720}
    return {"width": 1200, "height": 900}


def show_login_case(page, state):
    form = page.locator(".ssh-credentials-modal")
    form.wait_for()
    if state in ("masked", "reveal", "narrow"):
        password = form.locator("#ssh-login-password")
        password.fill("demo-only")
        if state == "reveal":
            form.locator(".ssh-secret-field__toggle").click()
            assert password.get_attribute("type") == "text"
    elif state not in ("ssh-login","jump","target", "only", "kubernetes", "busy", "missing-user", "missing-password"):
        form.locator("#ssh-login-method").select_option("privateKey")
        if state == "selected":
            form.locator("#connection-private-key").select_option("demo")
        elif state not in ("private", "missing-key"):
            form.locator(".ssh-private-key-action-button").click()
            dialog = page.locator(".ssh-key-import-dialog")
            dialog.wait_for()
            if state not in ("import","jump-import"):
                dialog.locator("input").first.fill("Preview")
                if state == "text":
                    dialog.locator(".ft-segmented-control__option").nth(1).click()
                    dialog.locator("textarea").wait_for()
                else:
                    dialog.locator(".ssh-key-import-dialog__file-button").click()
                    dialog.locator(".has-file").wait_for()
                    if state not in ("file", "duplicate"):
                        dialog.locator(".confirm-action-dialog__footer button").last.click()
                        if state in ("imported", "existing"):
                            form.locator(".ssh-private-key-notice").wait_for()
                        elif state == "import-error":
                            dialog.locator('[role="alert"]').wait_for()
                        else:
                            assert state == "import-busy"
                            dialog.locator('button[aria-busy="true"]').first.wait_for()
    if state.startswith("missing-") or state == "narrow":
        form.locator(".root-access-modal__body").evaluate("el => el.scrollTop = el.scrollHeight")
    page.mouse.move(2, 2)
    page.wait_for_timeout(200)


def show_serial_case(page, state):
    terminal = state in ("terminal", "lines", "pacing", "retry", "enter", "auto")
    if terminal:
        page.locator(".ssh-modal-nav button").nth(1).click()
        group = page.locator(".serial-reconnect-mode-group")
        group.wait_for()
        if state == "lines":
            for row in page.locator(".serial-local-echo-row label").all():
                row.click()
            assert page.locator(".serial-line-control-box input:disabled").count() == 2
        if state in ("enter", "auto"):
            group.locator("label").nth(1 if state == "enter" else 2).click()
        if state == "auto":
            assert group.locator("input[type=number]").input_value() == "5"
    else:
        button = page.locator(".serial-port-picker__refresh")
        if state != "scanning":
            page.locator(".serial-port-picker__refresh:enabled").wait_for()
        else:
            assert button.is_disabled()
        if state in ("identified", "anonymous", "manual"):
            port = "/dev/cu.demo10" if state == "anonymous" else "/dev/cu.demo2"
            page.locator(".serial-port-picker select").select_option(port)
            path = page.locator("input[placeholder^='/dev/cu.']")
            assert path.input_value() == port
            if state == "manual":
                path.fill("/dev/cu.manual")
                path.blur()
        if state == "failure":
            page.locator(".serial-port-picker__error").wait_for()
        if state == "software":
            page.locator(".ssh-form-page select").filter(has=page.locator('option[value=software]')).select_option("software")
        if state == "conflict":
            assert page.locator("option[value=half-duplex]").is_disabled()
    page.locator(".ssh-form-page").first.evaluate("""(el,state) => {
        while (el.scrollHeight <= el.clientHeight) el = el.parentElement
        el.scrollTop = ["terminal","lines"].includes(state) ? 0 : state==="pacing"
            ? el.querySelector(".serial-line-control-box").getBoundingClientRect().bottom - 68
            : el.scrollHeight
    }""",state)
    page.mouse.move(0, 0)
    page.wait_for_timeout(300)


def show_auth_case(page, case_id):
    page.locator(".connection-protocol").wait_for()
    state = case_id.split("-")[-1]
    nav = page.locator(".ssh-modal-nav button")
    if state in ("proxy", "forward"):
        nav.nth(1).click()
        forward = page.locator('select:has(option[value="example-jump"])')
        forward.wait_for(state="attached")
        if state == "forward":
            forward.select_option("example-jump", force=True)
            assert forward.input_value() == "example-jump"
        return
    advanced = case_id.startswith("auth-rdp-") and state not in ("general", "clear")
    if advanced:
        nav.nth(1).click()
        select = page.locator(".ssh-form-page select").first
        select.wait_for()
        assert select.locator('option[value="standard"]').is_disabled()
        if state != "pin":
            page.locator(".ssh-verification-fieldset button").click()
            assert select.locator('option[value="standard"]').is_enabled()
            if state != "reset":
                mode = {"login": "standard", "prompt": "tls-prompt"}.get(state, state)
                select.select_option(mode)
                if state in ("prompt", "login"):
                    nav.first.click()
                    page.locator(".connection-protocol").wait_for()
    if case_id.startswith("auth-serial"):
        show_serial_case(page, state)
        return
    if not advanced or state == "prompt":
        page.locator(".connection-protocol").evaluate("""el => {
            while (el.scrollHeight <= el.clientHeight) el = el.parentElement
            el.scrollTop = el.scrollHeight
        }""")
    if state in ("key", "legacy", "migrate", "keynote"):
        page.locator("#connection-private-key").evaluate("""el => {
            let p = el.parentElement
            while (p.scrollHeight <= p.clientHeight) p = p.parentElement
            p.scrollTop += el.getBoundingClientRect().top - 170
        }""")
        if state in ("migrate", "keynote"):
            page.locator(".ssh-private-key-action-button").last.click()
            page.locator(".ssh-key-import-dialog").wait_for()
            assert page.locator(".ssh-key-import-dialog .has-file").count() == int(state == "migrate")
    if case_id in ("auth-ssh-clear", "auth-ssh-undo", "auth-ssh-reveal"):
        page.locator("#connection-password").evaluate("""el => {
            let p = el.parentElement
            while (p.scrollHeight <= p.clientHeight) p = p.parentElement
            p.scrollTop += el.getBoundingClientRect().top - 170
        }""")
    if not advanced and state in ("reset", "busy"):
        button = page.locator(".saved-fingerprint-card__action")
        button.click()
        button.wait_for(state="detached")
    if state in ("clear", "undo", "otp"):
        field_id = "connection-otp-secret" if state == "otp" else "desktop-password" if "rdp" in case_id else "connection-password"
        field = page.locator(".ssh-secret-field").filter(has=page.locator("#" + field_id))
        field.locator(".ssh-secret-field__clear").click()
        assert field.locator("input").is_disabled()
        if state == "undo":
            field.locator(".ssh-secret-field__undo").click()
            assert field.locator("input").is_enabled()
    if state == "reveal":
        field = page.locator("#connection-password")
        field.fill("example-only")
        field.locator("..").locator(".ssh-secret-field__toggle").click()
        assert field.get_attribute("type") == "text"
    if state == "clipboard":
        page.locator(".connection-protocol input[type=checkbox]").last.click()
    if state == "hover":
        page.locator(".saved-fingerprint-card__action").hover()
    else:
        page.mouse.move(0, 0)
    page.wait_for_timeout(300)


def show_profile_case(page, case_id):
    state = case_id.removeprefix("profile-")
    page.locator(".connection-protocol").wait_for()

    def segment(title):
        page.locator(".ft-segmented-control__option").filter(has_text=title).click()

    if state == "interface-import":
        page.locator(".ssh-modal-nav button").filter(has_text="网络与代理").click()
        adapter = page.locator("#ssh-outbound-interface")
        assert adapter.input_value() == "v4"
        assert adapter.locator("option:checked").is_disabled()
        assert not page.locator(".network-interface-refresh").count()
    elif state.startswith("jump-"):
        page.locator(".ssh-modal-nav button").filter(has_text="网络与代理").click()
        page.get_by_text("经跳板机", exact=True).click()
        hops = page.locator(".ssh-jump-hop select")
        add = page.locator(".ssh-jump-hop__add")
        hops.first.select_option("relay")
        add.click()
        assert hops.nth(1).locator("option").all_text_contents() == ["选择一个连接…", "Edge (edge.example:22)"]
        hops.nth(1).select_option("edge")
        page.locator(".ssh-jump-hop__action").nth(3).click()
        assert page.locator(".ssh-jump-route li").all_text_contents() == ["FileTerm", "Edge", "Relay", "Production"]
        if state == "jump-full":
            add.click()
            assert hops.nth(2).locator("option:disabled").count() == 1
            assert page.locator(".ssh-jump-hops__feedback .network-field-hint--warning").count() == 2
            assert not page.locator(".ssh-jump-route").count()
    elif state in ("tags", "tagged"):
        field = page.locator(".ft-tag-input__field")
        field.fill("pro")
        field.press("ArrowDown")
        page.locator(".ft-tag-input__option.is-active").wait_for()
        if state == "tagged":
            field.press("Enter")
            page.locator(".ft-tag-input__chip").wait_for()
            field.blur()
    elif state in ("device", "vendor", "auto"):
        segment("网络设备")
        if state != "device":
            page.locator(".ssh-device-mode select").select_option("cisco")
            if state == "auto":
                segment("自动识别")
    elif state == "low":
        page.locator('label[for="connection-low-resource-mode"]').click()
        page.locator(".ssh-low-resource-mode__help").click()
        page.locator(".ssh-low-resource-mode__details").wait_for()
        assert page.locator("#connection-low-resource-mode").is_checked()
    elif state == "paths":
        page.locator('label[for="connection-follow-shell-cwd"]').click()
        assert not page.locator("#connection-follow-shell-cwd").is_checked()
        path = page.locator(".ssh-grid-default-paths input:not([type=checkbox])").first
        path.evaluate("""el => {
            while (el.scrollHeight <= el.clientHeight) el = el.parentElement
            el.scrollTop = 164
        }""")
        path.fill("/srv/data")
        assert path.input_value() == "/srv/data"
    elif state in ("alias", "alias-manual", "alias-chosen", "alias-auth", "sftp", "ftp", "ftp-auth", "ftps"):
        segment("其他")
        page.locator(".ssh-config-host-picker").wait_for()
        if state == "alias-manual":
            field = page.locator(".ssh-config-host-field input")
            field.fill("  gateway  ")
            field.blur()
            assert field.input_value() == "gateway"
        if state in ("alias-chosen", "alias-auth"):
            page.locator(".ssh-config-host-picker select").select_option("demo")
            page.get_by_text("将连接到", exact=False).wait_for()
        if state in ("sftp", "ftp", "ftp-auth", "ftps"):
            protocol = page.locator(".connection-protocol__body > .ft-select-shell select").first
            protocol.select_option("ftp" if state.startswith("ftp") else state)
            page.locator(".ssh-config-host-field").wait_for(state="detached")
        if state == "ftps":
            page.locator(".ssh-grid-auth select").first.select_option("implicit")
            page.locator(".ssh-grid-auth select").last.select_option("active")
            pin = page.locator("#connection-ftp-certificate-fingerprint")
            pin.fill("01" * 32)
            host = page.locator('input[placeholder^="example.com /"]')
            host.fill("mirror.example")
            host.blur()
            assert pin.input_value() == "01" * 32
        if state in ("alias-auth", "ftp-auth", "ftps"):
            page.locator(".ssh-auth-hint").evaluate("""el => {
                while (el.scrollHeight <= el.clientHeight) el = el.parentElement
                el.scrollTop = el.scrollHeight
            }""")
    page.mouse.move(0, 0)
    page.wait_for_timeout(300)


def show_import_case(page, case_id):
    dialog = page.locator(".connection-import-preview")
    dialog.wait_for()
    rows = dialog.locator(".connection-import-item")
    submit = dialog.locator(".primary-button")
    if case_id.endswith(("-overwrite", "-create", "-busy")):
        strategy = "create" if case_id.endswith("-create") else "overwrite"
        menu = dialog.locator(".connection-import-strategy")
        if menu.locator("select").count():
            menu.locator("select").select_option(strategy)
        else:
            menu.get_by_role("button").click()
            page.get_by_role("menuitem").nth(2 if strategy == "create" else 1).click()
        if strategy == "overwrite":
            rows.first.click()
    if case_id.endswith("-none"):
        rows.first.click()
        rows.nth(1).click()
    if case_id.endswith(("-invalid", "-none")):
        assert submit.is_disabled()
    if case_id.endswith("-busy"):
        submit.click()
        dialog.locator('[aria-busy="true"]').wait_for()
        assert dialog.locator("button:enabled, input:enabled, select:enabled").count() == 0
    if case_id.endswith("-scroll"):
        dialog.locator(".connection-import-list").evaluate("el => el.scrollTop=el.scrollHeight")
        assert dialog.locator(".connection-import-list").evaluate("el => el.scrollTop>0")
    if case_id.endswith("-narrow"):
        assert dialog.locator(".connection-import-item-status").first.is_hidden()
    page.mouse.move(2, 2)
    page.wait_for_timeout(300)


def show_manager_case(page, case_id):
    _, manager, state = case_id.split("-")
    commands = manager == "command"
    group, item = ("ops", "restart") if commands else ("operations", "production")
    nav = page.locator(f'.connection-manager-sidebar-item[data-fileterm-sort-id="{group}"]')
    folder = page.locator(f'.manager-row[data-fileterm-sort-id="{group}"]')
    row = page.locator(f'.manager-row[data-fileterm-sort-id="{item}"]')
    search = page.locator(".connection-manager-search input")
    folder.wait_for()
    if state in {"expanded", "hover", "menu", "delete", "deleting", "failure", "sort", "sorted"}:
        folder.click()
        row.wait_for()
    if state == "expanded":
        folder.focus()
        page.keyboard.press("Space")
        assert row.is_visible()
        for expanded in (False, True):
            page.keyboard.down("Enter")
            row.wait_for(state="visible" if expanded else "hidden")
            page.keyboard.up("Enter")
            assert row.is_visible() == expanded
    if state == "hover":
        row.locator('button[title="编辑"]').hover()
    elif state in {"menu", "delete", "deleting", "failure", "folder", "rename"}:
        target = nav if state in {"folder", "rename"} else row
        target.click(button="right")
        menu = page.locator(".context-menu")
        menu.wait_for()
        if state in {"delete", "deleting", "failure"}:
            menu.get_by_text("删除", exact=True).click()
            dialog = page.locator(".confirm-action-dialog")
            dialog.wait_for()
            if state != "delete":
                dialog.locator(".confirm-action-dialog__button--danger").click()
                if state == "deleting":
                    dialog.locator('[aria-busy="true"]').wait_for()
                    assert dialog.locator('button:disabled').count() >= 2
                else:
                    dialog.get_by_role("alert").wait_for()
        elif state == "rename":
            menu.get_by_text("重命名", exact=True).click()
            assert page.locator(".manager-inline-input").input_value() == "Operations"
    elif state in {"drawer", "new"}:
        page.locator(".drawer-trigger-btn").click()
        assert page.locator(".drawer-option-btn").count() == (2 if commands else 5)
        if state == "new":
            page.locator(".drawer-option-btn").filter(has_text="新建文件夹").click()
            page.locator(".manager-inline-input").wait_for()
    elif state in {"search", "empty"}:
        if state == "empty":
            nav.click()
            search.fill("no-match")
            page.locator(".connection-manager-empty").wait_for()
        else:
            search.fill("remote host" if commands else "server.example 22 deploy")
            row.wait_for()
            assert page.locator(".manager-row").count() == 1
    elif state in {"sort", "sorted"}:
        page.locator(".manager-sort-header").click()
        choices = page.get_by_role("menuitem")
        choices.first.wait_for()
        assert choices.count() == 7
        if state == "sorted":
            choices.nth(1 if commands else 2).click()
            assert page.locator(".manager-row").nth(1).get_attribute("data-fileterm-sort-id") == (
                "disk" if commands else "staging"
            )
    else:
        assert state == "expanded"
    if state != "hover":
        page.mouse.move(2, 2)
    page.wait_for_timeout(320)


def collect_dialog_metrics(locator):
    return locator.evaluate(
        """element => {
          const rect = element.getBoundingClientRect();
          const style = getComputedStyle(element);
          const header = element.querySelector(
            '.modal-header, .root-access-modal__header, .file-permission-dialog__header, .connection-manager-header, .confirm-action-dialog__header, .ssh-tunnel-dialog-header'
          );
          const title = element.querySelector(
            '.modal-header > span, .root-access-modal__title, .file-permission-dialog__title, .connection-manager-title, .confirm-action-dialog__title, .ssh-tunnel-dialog-title'
          );
          return {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
            background: style.backgroundColor,
            borderRadius: style.borderRadius,
            headerBackground: header ? getComputedStyle(header).backgroundColor : null,
            titleFont: title ? getComputedStyle(title).font : null,
            titleColor: title ? getComputedStyle(title).color : null
          };
        }"""
    )


def check_button_keys(button):
    button.evaluate("el => el.addEventListener('click', () => el.dataset.clicks = String(+el.dataset.clicks + 1))")
    for key in ("Enter", "Space"):
        button.evaluate("el => el.dataset.clicks = '0'")
        button.press(key)
        assert button.get_attribute("data-clicks") == "1", (button.get_attribute("aria-label"), key)


with sync_playwright() as playwright:
    browser_executable = os.environ.get("PLAYWRIGHT_CHROMIUM_EXECUTABLE")
    if not browser_executable:
        browser_executable = next(
            (
                path
                for path in [
                    shutil.which("chromium"),
                    shutil.which("chromium-browser"),
                    shutil.which("google-chrome"),
                    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
                    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
                    playwright.chromium.executable_path,
                ]
                if path and Path(path).is_file()
            ),
            None,
        )
    browser = playwright.chromium.launch(
        executable_path=browser_executable,
        headless=True,
    )
    page = browser.new_page(viewport={"width": 1200, "height": 900}, device_scale_factor=1)
    page.set_default_timeout(20_000)
    current_case = ["startup"]
    def record_page_error(error):
        errors.append(str(error))
        print("[page error]", current_case[0], error, flush=True)

    page.on("pageerror", record_page_error)
    page.on("requestfailed", lambda request: print("[request failed]", request.url, request.failure, flush=True))
    page.on(
        "console",
        lambda message: print("[browser console]", message.text, flush=True) if message.type == "error" else None,
    )
    page.goto(base, wait_until="domcontentloaded")
    page.wait_for_function("typeof window.renderPreview === 'function'")

    if config.get("lockOnly"):
        # Capture the active arrow without invoking any unlock handler.
        for mode in ("dark", "light"):
            for shape in ("pill", "classic"):
                page.evaluate("([mode, shape]) => window.renderPreview('custom-lock', mode, shape)", [mode, shape])
                field = page.locator("#session-lock-password")
                field.fill("demo")
                arrow = page.locator(".session-lock-card__submit-button.is-active")
                arrow.wait_for()
                page.evaluate("document.fonts.ready")
                radius = "el => getComputedStyle(el).borderTopLeftRadius"
                assert field.evaluate(radius) == "4px"
                assert arrow.evaluate(radius) == ("12px" if shape == "pill" else "4px")
                folder = mode if shape == "pill" else f"{mode}-classic"
                path = preview_dir / "custom" / "tauri" / folder / "custom-lock.png"
                page.locator(".session-lock-card").screenshot(path=str(path), animations="disabled")
                print(f"Checked lock radii and captured {folder}", flush=True)
        browser.close()
        if errors:
            raise RuntimeError("Browser page errors: " + "; ".join(errors))
        sys.exit(0)

    for mode in ["dark", "light"]:
        for shape in ["pill", "classic"]:
            folder = mode if shape == "pill" else f"{mode}-classic"
            output_dir = preview_dir / folder
            output_dir.mkdir(parents=True, exist_ok=True)
            for case_id in inventory:
                current_case[0] = f"{mode}/{shape}/{case_id}"
                viewport = viewport_for(case_id)
                page.set_viewport_size(viewport)

                if case_id == "form-control-radius":
                    page.goto(f"{base}/preview/form-control-radius.html?theme={mode}", wait_until="domcontentloaded")
                    page.evaluate("shape => { document.querySelector('.preview-tools').hidden = true; document.documentElement.dataset.buttonShape = shape; }", shape)
                    page.evaluate("async () => { await document.fonts.ready; return true; }")
                    assert page.locator("#port-demo").evaluate("el => getComputedStyle(el).appearance") == "textfield"
                    main = page.locator("main")
                    box = main.evaluate(
                        "element => { const r = element.getBoundingClientRect(); return {x:r.x,y:r.y,width:r.width,height:r.height,background:getComputedStyle(element).backgroundColor}; }"
                    )
                    image_path = output_dir / f"{case_id}.png"
                    page.screenshot(path=str(image_path), full_page=True, animations="disabled")
                    metrics.append(
                        {
                            "id": case_id,
                            "title": titles.get(case_id, "表单与设置控件圆角"),
                            "variant": mode,
                            "shape": shape,
                            "target": "main (full page)",
                            **box,
                            "viewport": viewport,
                        }
                    )
                    continue

                page.goto(base, wait_until="domcontentloaded")
                page.wait_for_function("typeof window.renderPreview === 'function'")
                if case_id.startswith(("manage-", "connection-import")):
                    page.evaluate("() => { for (const k of ['command','connection']) localStorage.removeItem('fileterm.' + k + '-manager.sort') }")
                page.evaluate(
                    "args => window.renderPreview(args.id, args.mode, args.shape)",
                    {"id": case_id, "mode": mode, "shape": shape},
                )
                page.evaluate("async () => { await document.fonts.ready; return true; }")
                page.wait_for_timeout(100)

                if case_id == "command-draft-no-cr":
                    assert not page.locator(".command-editor-checkbox-row input").is_checked()

                if case_id == "serial-transfer-picker":
                    page.locator(".serial-transfer-panel summary").click()
                if case_id == "serial-quick-loop":
                    page.locator(".serial-quick-panel summary").click()
                    page.locator(".serial-quick-panel__compose input").first.fill("hello")
                    page.locator(".serial-quick-panel__loop button").click()
                    assert page.locator(".serial-quick-panel__compose input").first.is_disabled()
                if case_id == "proxy-test-target":
                    page.locator(".proxy-edit-modal .ssh-modal-nav button").nth(2).click()
                    page.locator(".proxy-edit-modal input[placeholder*='github.com']").fill("example.test:443")
                if case_id == "desktop-rdp-settings-graphics":
                    page.locator(".remote-desktop-display-controls .dropdown-select-trigger").nth(1).click()
                    page.locator("[role=menu]").wait_for()
                    page.mouse.move(1, 1)
                if case_id in (
                    "desktop-rdp-status-refused", "desktop-rdp-status-disconnected",
                    "desktop-rdp-status-display", "desktop-rdp-status-certificate", "tunnel-profile",
                ):
                    selector = ".tunnel-profile-note" if case_id == "tunnel-profile" else ".remote-desktop-status.is-disconnected"
                    assert page.locator(selector).evaluate_all(
                        "nodes => nodes.length > 0 && nodes.every(n => n.classList.contains('inline-notice') && getComputedStyle(n).borderRadius === '4px')"
                    ), case_id

                if case_id == "dropdown-last-visible":
                    page.locator("#long-menu").click()
                    page.locator(".dropdown-select-menu button:first-child:focus").wait_for()
                    page.mouse.move(0, 0)
                    page.keyboard.press("End")
                    page.locator(".dropdown-select-menu button:last-child:focus").wait_for()
                    assert page.locator("#long-menu").inner_text().strip() == "Option 1"
                    page.wait_for_timeout(200)
                elif case_id.startswith("security-lock-"):
                    field = page.locator("#session-lock-password")
                    assert field.evaluate("el => document.activeElement === el")
                    if case_id.endswith("invalid"):
                        field.fill("fixture")
                        field.press("Enter")
                        page.locator(".session-lock-card__error").wait_for()
                        page.wait_for_function("!document.querySelector('.session-lock-card--shake')")
                        assert not field.input_value()
                elif case_id.startswith("connection-import"):
                    show_import_case(page, case_id)
                elif case_id.startswith("manage-"):
                    show_manager_case(page, case_id)
                elif case_id == "home-quick-hover":
                    page.locator(".overview-actions .action-card").nth(1).hover()
                elif case_id == "home-quick-focus":
                    actions = page.locator(".overview-actions .action-card")
                    actions.first.focus()
                    page.keyboard.press("Tab")
                    assert actions.nth(1).evaluate("el => el.matches(':focus-visible')")
                elif case_id in {"tasks-mcp", "tasks-cli"}:
                    page.locator(".transfer-session-source").wait_for()
                    if case_id == "tasks-cli":
                        page.locator(".transfer-session-hide").hover()
                    else:
                        page.locator(".transfer-session-jump").wait_for()
                    page.wait_for_timeout(220)
                elif case_id.startswith("tasks-"):
                    popover = page.locator(".transfer-popover")
                    if not popover.count():
                        page.locator(".transfer-summary-button").click()
                    popover.wait_for()
                    if case_id in {"tasks-recovery", "tasks-resuming"}:
                        assert popover.locator(".transfer-clear-button").is_disabled()
                    if case_id in {"tasks-history", "tasks-clearing"}:
                        popover.get_by_text("已完成/终止", exact=True).click()
                        assert popover.locator(".transfer-row").count() == 2
                        if case_id == "tasks-clearing":
                            popover.locator(".transfer-clear-button").click()
                            popover.locator('.transfer-clear-button[aria-busy="true"]').wait_for()
                    elif case_id in {"tasks-busy", "tasks-resuming"}:
                        for row in popover.locator(".transfer-row").all():
                            row.locator(".transfer-cancel").first.click()
                        assert popover.locator('.transfer-row[aria-busy="true"]').count() == 2
                        if case_id == "tasks-busy":
                            popover.locator(".transfer-popover-head .app-close-button").click()
                            page.locator(".transfer-summary-button").click()
                            assert popover.locator('.transfer-row[aria-busy="true"]').count() == 2
                    elif case_id in {"tasks-force", "tasks-discarding"}:
                        popover.locator(".transfer-cancel").click()
                        dialog = page.locator(".confirm-action-dialog")
                        dialog.wait_for()
                        assert dialog.locator(".confirm-action-dialog__button--secondary").evaluate("el => el === document.activeElement")
                        if case_id == "tasks-force":
                            page.evaluate("window.dispatchEvent(new Event('preview-transfer-snapshot'))")
                            page.locator('[data-transfer-revision="1"]').wait_for()
                            assert not popover.locator(".transfer-cancel").count()
                            dialog.locator(".confirm-action-dialog__button--danger").click()
                            dialog.wait_for(state="hidden")
                            assert not popover.locator('.transfer-row[aria-busy="true"]').count()
                            page.evaluate("window.dispatchEvent(new Event('preview-transfer-snapshot'))")
                            popover.locator(".transfer-cancel").click()
                            dialog.wait_for()
                        if case_id == "tasks-discarding":
                            dialog.locator(".confirm-action-dialog__button--danger").click()
                            popover.locator('.transfer-cancel[aria-busy="true"]').wait_for()
                    elif case_id == "tasks-active":
                        assert popover.locator(".transfer-progress").count() == 1
                    if case_id in {"tasks-busy", "tasks-resuming", "tasks-discarding"}:
                        page.evaluate("window.dispatchEvent(new Event('preview-transfer-snapshot'))")
                        page.locator('[data-transfer-revision="1"]').wait_for()
                        page.evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))")
                        expected = 1 if case_id == "tasks-discarding" else 2
                        assert popover.locator('.transfer-row[aria-busy="true"]').count() == expected, case_id
                        assert not popover.locator(".transfer-cancel:enabled").count(), case_id
                    page.mouse.move(0, 0)
                    page.wait_for_timeout(360)
                elif case_id.startswith("tool-"):
                    transfer = case_id.startswith("tool-transfer-")
                    page.locator(".file-transfer-workspace" if transfer else ".vc-workspace").wait_for()
                    back = page.locator(".file-transfer-workspace__back-home" if transfer else ".vc-back-home-btn")
                    if case_id == "tool-transfer-keyboard-session":
                        tabs = page.locator(".fs-tabs .fs-tab")
                        assert tabs.count() == 2
                        for tab in tabs.all():
                            check_button_keys(tab.locator(".app-close-button"))
                        tabs.last.focus()
                        page.keyboard.press("Tab")
                        assert tabs.last.locator(".app-close-button").evaluate("el => el === document.activeElement")
                    copy = case_id.startswith("tool-transfer-copy-")
                    assert back.count() == (0 if copy or case_id.endswith(("-session", "-offline")) else 1)
                    page.mouse.move(0, 0)
                    if copy:
                        page.get_by_text("production.yaml", exact=True).first.click()
                        if not case_id.endswith("-skip"):
                            page.locator(".file-transfer-workspace__policy select").select_option("replace")
                        page.locator(".file-transfer-workspace__toolbar button").last.click()
                        dialog = page.locator(".confirm-action-dialog")
                        dialog.wait_for()
                        assert dialog.locator("button").first.evaluate("b => b === document.activeElement")
                        if case_id.endswith("-busy"):
                            dialog.locator("button").last.click()
                            page.locator('.confirm-action-dialog[aria-busy="true"]').wait_for()
                            page.keyboard.press("Escape")
                            assert dialog.locator("button:disabled").count() == 2
                        elif case_id.endswith(("-failed", "-queued")):
                            page.evaluate("""() => {
                                let attempt = 0
                                window.fileterm.downloadRemotePath = async (...args) => {
                                    if (args.at(-1).conflictPolicy !== "replace") throw new Error("wrong policy")
                                    if (++attempt === 1) throw "目标目录不可写"
                                }
                            }""")
                            dialog.locator("button").last.click()
                            feedback = page.locator(".file-transfer-workspace__feedback")
                            feedback.locator('[role="alert"]').wait_for()
                            assert feedback.inner_text() == "目标目录不可写"
                            if case_id.endswith("-queued"):
                                page.locator(".file-transfer-workspace__toolbar button").last.click()
                                dialog.locator("button").last.click()
                                feedback.locator('[role="status"]').wait_for()
                                assert feedback.inner_text() == "已加入传输队列: 1"
                        page.mouse.move(0, 0)
                    elif case_id.endswith("-hover"):
                        back.hover()
                    elif case_id.endswith("-policy"):
                        policy = page.locator(".file-transfer-workspace__policy select")
                        policy.select_option("replace")
                        assert policy.input_value() == "replace"
                        policy.blur()
                    elif case_id.endswith(("-tasks", "-filter")):
                        page.locator(".transfer-summary-button").click()
                        page.locator(".transfer-popover").wait_for()
                        if case_id.endswith("-filter"):
                            page.locator(".transfer-filters").get_by_text("进行中", exact=True).click()
                            page.locator(".transfer-filters").get_by_text("服务器间复制", exact=True).click()
                            assert not page.locator(".transfer-clear-button").count()
                        page.mouse.move(0, 0)
                    page.wait_for_timeout(380)
                elif case_id.startswith("home-background"):
                    page.get_by_text("后台会话", exact=True).first.click()
                    rows = page.locator(".background-session-row")
                    rows.nth(3).wait_for()
                    if case_id in {"home-background-search", "home-background-empty"}:
                        search = page.locator(".background-sessions-page input[type=search]")
                        search.fill("backup" if case_id.endswith("-search") else "no-match")
                        if case_id.endswith("-search"):
                            assert rows.count() == 1 and "Archive" in rows.first.inner_text()
                        else:
                            page.locator(".background-session-empty").wait_for()
                    elif case_id == "home-background-sort":
                        page.locator(".background-sessions-page .manager-sort-header").click()
                        page.get_by_role("menuitem").last.click()
                        assert "Console" in rows.first.inner_text()
                    elif case_id == "home-background-close":
                        for row in rows.all():
                            check_button_keys(row.locator(".background-session-actions button").first)
                        close = rows.first.locator(".background-session-actions button").last
                        if shape == "classic":
                            close.press("Enter" if mode == "dark" else "Space")
                        else:
                            close.click()
                        page.locator(".confirm-action-dialog").wait_for()
                    page.mouse.move(0, 0)
                    page.wait_for_timeout(400)
                elif case_id.startswith("home-approval-"):
                    page.locator(".external-operation-confirmation").wait_for()
                    page.wait_for_timeout(320)
                elif case_id.startswith("home-proxy-"):
                    state = case_id.split("-")[-1]
                    page.get_by_text("代理与隧道", exact=True).first.click()
                    rows = page.locator(".proxy-manager-table .manager-row")
                    rows.nth(3).wait_for()
                    page.wait_for_timeout(350)
                    if state in ("menu", "active", "delete", "tunnel", "failure"):
                        index = 0 if state == "active" else 1 if state == "tunnel" else 2
                        rows.nth(index).locator(".manager-name-cell").click(button="right")
                        menu = page.get_by_role("menuitem")
                        menu.first.wait_for()
                        if state in ("delete", "tunnel", "failure"):
                            menu.last.click()
                            dialog = page.locator(".confirm-action-dialog")
                            dialog.wait_for()
                            if state == "failure":
                                dialog.locator("button").last.click()
                                dialog.get_by_text("代理仍有关联连接，请先解绑。", exact=False).wait_for()
                    elif state == "failed":
                        rows.first.locator(".proxy-manager-tunnel-error").wait_for()
                    elif state in ("pending", "rejected", "stopping"):
                        stop = rows.first.locator(".proxy-manager-tunnel-stop")
                        if state != "stopping":
                            stop.click()
                        if state == "rejected":
                            page.get_by_text("停止隧道失败，请重试。", exact=True).wait_for()
                        else:
                            stop.locator(".manager-action-spinner").wait_for()
                            assert stop.is_disabled()
                    elif state != "list":
                        rows.nth(2).locator(".proxy-manager-bound-link").click()
                        choices = page.locator(".proxy-assignment-row")
                        choices.nth(5).wait_for()
                        if state in ("search", "empty"):
                            page.locator(".proxy-assignment-toolbar input").fill("备用出口" if state == "search" else "no-match")
                        if state in ("review", "custom", "back", "saved", "stale"):
                            choices.nth(0).click()
                            choices.nth(1).click()
                            if state in ("custom", "back"):
                                choices.nth(2).click()
                            page.locator(".proxy-assignment-dialog .ft-dialog__footer button").last.click()
                            page.locator(".proxy-assignment-review").wait_for()
                            if state in ("saved", "stale"):
                                page.locator(".proxy-assignment-review button").last.click()
                                page.locator(".proxy-assignment-notice").wait_for()
                            if state == "back":
                                page.get_by_text("返回选择", exact=True).click()
                                choices.first.wait_for()
                    page.mouse.move(0,0)
                    page.wait_for_timeout(350)
                elif case_id.startswith("home-keys-"):
                    state = case_id.split("-")[-1]
                    if state in ("failure", "retained"):
                        page.evaluate("""() => {
                            const api = window.fileterm
                            const rejectDelete = api.deleteSshKey
                            api.onSshKeysChanged = listener => {
                                api.deleteSshKey = async id => {
                                    const keys = await api.listSshKeys()
                                    listener(keys.map(key => key.id === id ? {...key, usageCount: 1} : key))
                                    return rejectDelete(id)
                                }
                                return () => { api.deleteSshKey = rejectDelete }
                            }
                        }""")
                    page.get_by_text("密钥管理器", exact=True).first.click()
                    page.locator(".ssh-key-manager-row").nth(1).wait_for()
                    page.wait_for_timeout(350)
                    if state in ("expanded", "empty"):
                        page.locator('.manager-row[data-fileterm-sort-id="demo"]').click()
                        page.locator(".ssh-key-empty-folder" if state == "empty" else ".ssh-key-nested-row").wait_for()
                    elif state in ("create", "collision"):
                        page.locator(".connection-manager-floating-drawer .drawer-trigger-btn").click()
                        page.locator(".drawer-option-btn.secondary-btn").click()
                        field = page.locator(".ssh-key-folder-create-row input")
                        field.wait_for()
                        if state == "collision":
                            field.fill("测试")
                            field.press("Enter")
                            assert field.input_value() == "测试"
                    elif state in ("import", "duplicate", "text"):
                        page.locator(".ssh-key-manager-main .drawer-trigger-btn, .connection-manager-floating-drawer .drawer-trigger-btn").first.click()
                        page.locator(".drawer-option-btn.primary-btn").first.click()
                        page.locator(".ssh-key-import-dialog").wait_for()
                        if state == "duplicate":
                            page.locator(".ssh-key-import-dialog__file-button").click()
                            page.locator(".ssh-key-import-dialog__duplicate-notice").wait_for()
                        elif state == "text":
                            page.get_by_text("填写文本", exact=True).click()
                            page.locator(".ssh-key-import-dialog textarea").wait_for()
                    elif state != "list":
                        target = "demo" if state in ("folder", "rename", "remove", "conflict") else "k1" if state == "used" else "k0"
                        page.locator(f'.manager-row[data-fileterm-sort-id="{target}"]').click(button="right")
                        menu = page.get_by_role("menuitem")
                        menu.first.wait_for()
                        if state in ("delete", "failure", "retained", "remove", "conflict"):
                            menu.last.click()
                            dialog = page.locator(".confirm-action-dialog")
                            dialog.wait_for()
                            if state in ("failure", "retained", "conflict"):
                                dialog.locator("button").last.click()
                                dialog.locator('[role="alert"]').wait_for()
                                if state == "retained":
                                    page.keyboard.press("Escape")
                                    dialog.wait_for(state="hidden")
                                    page.locator(".ssh-key-manager-error").wait_for()
                        elif state == "note":
                            menu.first.click()
                            page.locator(".ssh-key-import-dialog").wait_for()
                        elif state == "rename":
                            menu.first.click()
                            page.locator(".manager-row input").first.wait_for()
                    page.mouse.move(0, 0)
                    page.wait_for_timeout(320)
                elif case_id.startswith("home-call-"):
                    page.get_by_text("调用记录", exact=True).first.click()
                    rows = page.locator(".mcp-call-log-row")
                    rows.nth(1).wait_for()
                    if case_id == "home-call-masked":
                        assert rows.first.locator(".mcp-call-log-detail").inner_text() == "••••"
                        assert "server.example" not in page.locator(".mcp-call-log-body").inner_html()
                        assert rows.nth(1).locator(".mcp-call-log-result").get_attribute("title") == rows.nth(1).locator(".mcp-call-log-result span").inner_text()
                        page.evaluate("""() => {
                            const write = async value => { window.previewCopy = JSON.parse(value) }
                            window.fileterm.writeClipboardText = write
                            Object.defineProperty(navigator, "clipboard", { configurable: true, value: {writeText: write} })
                        }""")
                        rows.first.press("Enter")
                        dialog = page.locator(".mcp-call-log-dialog")
                        dialog.wait_for()
                        assert not dialog.locator("pre").count()
                        assert not any(value in dialog.inner_html() for value in ("session-preview", "/srv/config", "server.example"))
                        page.get_by_role("button", name="复制脱敏 JSON", exact=True).click()
                        dialog.wait_for(state="hidden")
                        assert page.evaluate("window.previewCopy") == {
                            "ts":"2026-11-28T09:14:35.000Z", "source":"mcp", "action":"read_file",
                            "approval":"user", "status":"call-succeeded", "durationMs":138, "execution":{"exitCode":0}
                        }
                        rows.nth(1).click()
                        dialog.wait_for()
                        assert not dialog.locator("pre, .mcp-call-log-error").count()
                        assert "Permission denied" not in dialog.inner_html()
                        page.get_by_role("button", name="复制脱敏 JSON", exact=True).click()
                        dialog.wait_for(state="hidden")
                        assert page.evaluate("window.previewCopy") == {
                            "ts":"2026-11-28T09:12:35.000Z", "source":"cli", "action":"run_command",
                            "approval":"not-required", "status":"command-failed", "durationMs":32, "execution":{"exitCode":1}
                        }
                        rows.first.click()
                    if case_id in {"home-call-detail", "home-call-params", "home-call-copy-failed"}:
                        rows.first.press("Enter")
                    elif case_id == "home-call-error":
                        rows.nth(1).click()
                    if case_id != "home-call-records":
                        page.locator(".mcp-call-log-dialog").wait_for()
                    if case_id == "home-call-copy-failed":
                        page.evaluate("""() => {
                            const fail = async () => { throw new Error("无法确认已复制，请重试。") }
                            window.fileterm.writeClipboardText = fail
                            Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: fail } })
                            document.execCommand = () => false
                        }""")
                        page.get_by_role("button", name="复制 JSON", exact=True).click()
                        page.get_by_text("无法确认已复制，请重试。", exact=True).wait_for()
                    if case_id == "home-call-params":
                        page.locator(".mcp-call-log-dialog .external-operation-confirmation__content").evaluate(
                            "el => el.scrollTop = el.scrollHeight"
                        )
                    page.mouse.move(0, 0)
                    page.wait_for_timeout(320)
                elif case_id == "home-card-hover":
                    card = page.locator(".overview-recent .recent-card:has(.recent-icon-svn)").first
                    card.hover()
                    card.locator(".recent-action").hover()
                    page.wait_for_timeout(320)
                elif case_id.startswith("version-svn-cli-"):
                    state = case_id.removeprefix("version-svn-cli-")
                    page.get_by_role("button", name="重连", exact=True).wait_for()
                    if state == "manual":
                        page.get_by_role("status").filter(has_text="请手动安装").wait_for()
                    else:
                        install = page.get_by_role("button", name="安装 SVN 命令行工具 · Homebrew")
                        install.wait_for()
                        if state != "offer":
                            install.click()
                        if state == "busy":
                            page.locator('.svn-cli-installer [aria-busy="true"]').wait_for()
                        elif state == "failed":
                            page.get_by_role("alert").filter(has_text="安装未完成").wait_for()
                            assert install.is_enabled()
                        elif state == "ready":
                            page.get_by_role("status").filter(has_text="已安装").wait_for()
                    page.mouse.move(0, 0)
                    page.wait_for_timeout(300)
                elif case_id.startswith("version-"):
                    page.locator('.svn-workspace[aria-busy="false"]').wait_for()
                    if case_id.endswith("-diff") or case_id == "version-git-inline":
                        page.locator(".vc-review-path .vc-added").wait_for()
                        page.locator(".monaco-diff-editor .view-line").first.wait_for()
                        if case_id == "version-svn-diff":
                            row = page.locator('.vc-file input[aria-label="docs/guide.md"]')
                            row.check()
                            page.locator('.vc-file button[aria-label="docs/guide.md"]').click()
                            page.locator('.vc-review-path strong[title="docs/guide.md"]').wait_for()
                            page.locator('.vc-bar button[aria-label="刷新"]').click()
                            page.locator('.vc-review-path strong[title="README.md"]').wait_for()
                            assert not row.is_checked()
                            page.locator(".vc-review-path .vc-added").wait_for()
                        elif case_id == "version-git-inline":
                            page.get_by_role("button", name="并排对比", exact=True).click()
                            page.locator(".monaco-diff-editor .inline-deleted-margin-view-zone").first.wait_for()
                        elif case_id == "version-ssh-diff":
                            page.locator(".vc-source strong", has_text="SSH · 开发服务器").wait_for()
                    elif case_id in {"version-git-conflict", "version-svn-conflict", "version-git-partial"}:
                        page.locator(".vc-review-path .vc-added").wait_for()
                        page.locator(".monaco-diff-editor .view-line").first.wait_for()
                        if case_id.endswith("-partial"):
                            page.locator('.vc-file input[aria-label$="src/settings.ts"]').check()
                            page.locator(".vc-group-header input:indeterminate").wait_for(state="attached")
                        else:
                            page.locator(".svn-conflict[role=alert]").wait_for()
                            page.locator('.vc-file button[aria-label="src/conflict.ts"]').hover()
                            row = page.locator(".vc-file", has_text="conflict.ts")
                            row.locator(".vc-row-actions button").first.wait_for()
                            assert row.locator(".vc-row-actions button").count() == 1
                    elif case_id in {"version-git-history", "version-git-expanded"}:
                        page.locator(".vc-review-path").wait_for()
                        page.locator(".vc-tab").nth(1).click()
                        page.locator(".vc-graph-virtual-item").nth(1).wait_for()
                        if case_id == "version-git-history":
                            query = page.locator(".vc-graph-filter input")
                            remote = page.locator(".vc-graph-remote-toggle input")
                            query.fill("missing-fixture")
                            page.locator(".vc-graph-remote-toggle").click()
                            assert not remote.is_checked()
                            page.locator(".vc-tab").first.click()
                            page.locator(".vc-review-path").wait_for()
                            page.locator(".vc-tab").nth(1).click()
                            page.locator(".vc-graph-virtual-item").nth(1).wait_for()
                            assert query.input_value() == "" and remote.is_checked()
                            page.mouse.move(0, 0)
                        if case_id.endswith("-expanded"):
                            page.locator(".vc-graph-entry .vc-graph-row[aria-expanded]").first.click()
                            page.locator(".vc-graph-detail-msg").first.wait_for()
                    elif case_id in {"version-svn-preview", "version-svn-export"}:
                        page.locator(".svn-row", has_text="README.md").click()
                        page.locator(".svn-pane pre").wait_for()
                        if case_id == "version-svn-export":
                            page.get_by_role("button", name="导出", exact=True).click()
                            page.locator(".svn-destination", has_text="README.md").wait_for()
                    elif case_id == "version-svn-checkout":
                        page.get_by_role("button", name="检出", exact=True).click()
                        page.locator(".svn-destination").wait_for()
                    elif case_id == "version-svn-repository":
                        page.locator(".svn-log").first.wait_for()
                    else:
                        page.locator(".svn-empty").wait_for()
                    page.locator("img.ft-file-icon").evaluate_all(
                        "icons => Promise.all(icons.map(icon => icon.decode()))"
                    )
                    if not case_id.endswith("-conflict"):
                        page.mouse.move(0, 0)
                elif case_id == "connection-svn-edit":
                    page.locator('.ssh-field-hint[role="status"]').evaluate(
                        'el => el.scrollIntoView({block:"end"})'
                    )
                elif case_id.startswith("settings-file-icons"):
                    label = page.get_by_text("文件区域图标主题", exact=True)
                    label.evaluate('el => el.scrollIntoView({block:"center"})')
                    files = page.get_by_label("文件区域图标主题", exact=True)
                    versions = page.get_by_label("版本控制图标主题", exact=True)
                    versions.wait_for()
                    if case_id.endswith("-open"):
                        (files if case_id == "settings-file-icons-open" else versions).click()
                        page.get_by_role("menuitem").first.wait_for()
                    elif case_id.endswith("-swapped"):
                        files.select_option("jetbrains")
                        versions.select_option("fileterm")
                        versions.blur()
                    page.mouse.move(0, 0)
                    page.wait_for_timeout(320)
                elif case_id == "settings-update-route-remove":
                    page.get_by_role("button", name="移除 gh-proxy.com").click()
                    page.get_by_role("dialog").filter(has_text="移除这条线路").wait_for()
                    assert "https://gh-proxy.com" in page.get_by_role("dialog").inner_text()
                elif case_id.startswith("settings-ai"):
                    delete = page.locator(".ai-settings-footer-actions .ai-settings-danger-button")
                    delete.wait_for()
                    if case_id == "settings-ai-clear":
                        page.locator(".ai-settings-clear-key-btn").click()
                        page.locator(".ai-settings-toggle-row", has_text="允许 HTTP 连接").click()
                        page.locator(".ai-settings-warning").wait_for()
                        assert page.locator('.ai-settings-form input[type=password]').is_disabled()
                    if case_id in {"settings-ai-auto","settings-ai-budget"}:
                        editor = page.locator(".ai-model-capability-editor" if case_id.endswith("budget") else ".ai-settings-model-capability-auto-hint")
                        editor.wait_for()
                        editor.evaluate("el => el.scrollIntoView({block:'center'})")
                        if case_id.endswith("budget"):
                            assert editor.locator("input[type=number]").first.input_value() == "512"
                            assert editor.locator("input[type=number]").last.input_value() == "4096"
                            assert editor.locator("input[type=checkbox]").is_checked()
                    elif case_id != "settings-ai":
                        delete.evaluate("""el => {
                            let pane = el.parentElement
                            while (pane && !(pane.scrollHeight > pane.clientHeight && /auto|scroll/.test(getComputedStyle(pane).overflowY))) pane = pane.parentElement
                            if (pane) pane.scrollTop = pane.scrollHeight
                        }""")
                    if case_id == "settings-ai-testing":
                        page.locator(".ai-settings-footer-actions .ai-settings-secondary-button").click()
                        page.locator('.ai-settings-secondary-button[aria-busy="true"]').wait_for()
                    if case_id in {"settings-ai-delete", "settings-ai-deleting"}:
                        delete.click()
                        page.locator(".confirm-action-dialog__title").wait_for()
                        if case_id.endswith("-deleting"):
                            page.locator(".confirm-action-dialog__button--danger").click()
                            page.locator(".confirm-action-dialog__button--secondary:disabled").wait_for()
                    page.mouse.move(0, 0)
                    page.wait_for_timeout(320)
                elif case_id.startswith("settings-agent"):
                    page.locator(".agent-mcp-clients .agent-mcp-client-card").nth(4).wait_for()
                    if case_id == "settings-agent-full":
                        page.locator(".agent-mcp-policy-notice.is-warning").wait_for()
                    if case_id == "settings-agent-profiles":
                        page.locator(".agent-mcp-profile-option input:checked").wait_for()
                    if case_id in {"settings-agent-cli", "settings-agent-copied"}:
                        page.locator("#agent-mcp-tab-cli").click()
                        page.locator(".agent-mcp-direct-cli-card").wait_for()
                    if case_id not in {"settings-agent", "settings-agent-full"}:
                        page.locator(".ft-subtab-bar").evaluate("""(bar, name) => {
                            let pane = bar.parentElement
                            while (pane && !(pane.scrollHeight > pane.clientHeight && /auto|scroll/.test(getComputedStyle(pane).overflowY))) pane = pane.parentElement
                            if (!pane) throw Error("Missing agent settings scroll region")
                            const y = el => el.getBoundingClientRect().top - bar.closest(".settings-modal").getBoundingClientRect().top
                            if (name === "settings-agent-scope" || name === "settings-agent-profiles") pane.scrollTop += y(document.querySelector(".agent-mcp-connection-options")) - 130
                            else if (name === "settings-agent-mcp") pane.scrollTop += y(bar) - 68
                            else pane.scrollTop = pane.scrollHeight
                        }""", case_id)
                    if case_id == "settings-agent-copied":
                        page.locator(".agent-mcp-persistent-agent-command button").click()
                        page.get_by_text("常驻 CLI JSONL 命令已复制", exact=True).scroll_into_view_if_needed()
                    page.mouse.move(0,0)
                    page.wait_for_timeout(320)
                elif case_id == "settings-sync-conflict":
                    page.locator(".sync-op-btn").first.click()
                    page.get_by_text("WebDAV ETag 冲突", exact=False).first.wait_for()
                    page.mouse.move(0, 0)
                    page.wait_for_timeout(450)
                elif case_id == "settings-sync-s3-busy":
                    page.get_by_role("button", name="测试连接", exact=True).click()
                    page.locator("#settings-sync-tab-s3").click()
                    page.locator("#settings-sync-panel-s3 fieldset[inert]").wait_for()
                    page.mouse.move(0, 0)
                    page.wait_for_timeout(450)
                elif case_id.startswith("settings-sync-s3-"):
                    page.locator("#settings-sync-tab-s3").click()
                    form = page.locator("#settings-sync-panel-s3 .webdav-sync-form")
                    form.wait_for()
                    if case_id.endswith("-custom"):
                        form.locator(".webdav-checkbox").last.click()
                        form.locator(".settings-tools-hint").wait_for()
                    else:
                        form.locator(".dropdown-select-trigger").first.click()
                        page.get_by_role("menuitem", name="Cloudflare R2" if case_id.endswith("-r2") else "缤纷云 Bitiful S4").click()
                    page.locator("#settings-sync-panel-s3 h3").click()
                    page.mouse.move(0, 0)
                    page.wait_for_timeout(450)
                elif case_id == "settings-sync-password":
                    page.locator(".sync-security-link").first.click()
                    page.locator(".security-settings-panel input[autocomplete=new-password]:focus").wait_for()
                    page.mouse.move(0, 0)
                    page.wait_for_timeout(650)
                elif case_id.startswith(("settings-security-remove", "settings-security-reset")):
                    remove = case_id.startswith("settings-security-remove")
                    page.locator(".security-reset-password-button").nth(0 if remove else 1).click()
                    dialog = page.locator(capture_targets[case_id])
                    dialog.wait_for()
                    if case_id.endswith(("-busy", "-failed")):
                        if remove:
                            dialog.locator("input").fill("fixture")
                        dialog.locator(".confirm-action-dialog__button--danger").click()
                        if case_id.endswith("-failed"):
                            dialog.get_by_role("alert").wait_for()
                    page.mouse.move(0, 0)
                    page.wait_for_timeout(450)
                elif case_id.startswith("server-") or case_id in {"settings-local-terminal","settings-security-actions","settings-sync"}:
                    if case_id in {"server-topology-link-remove", "server-topology-link-failed"}:
                        page.locator(".server-topology__link-hit").first.dispatch_event("click")
                        page.get_by_role("button", name="删除连线", exact=True).first.click()
                        page.get_by_role("dialog").last.wait_for()
                        if case_id.endswith("-failed"):
                            page.evaluate("() => { window.restoreBoardWrite = Storage.prototype.setItem; Storage.prototype.setItem = () => { throw new Error('fixture') } }")
                            try:
                                dialog = page.get_by_role("dialog").last
                                dialog.get_by_role("button", name="删除连线", exact=True).click()
                                dialog.get_by_role("alert").wait_for()
                            finally:
                                page.evaluate("() => { Storage.prototype.setItem = window.restoreBoardWrite; delete window.restoreBoardWrite }")
                    elif case_id == "server-topology-proxy-error":
                        page.get_by_text("无法读取代理配置。", exact=True).wait_for()
                    elif case_id.startswith("server-topology"):
                        page.locator(".server-topology__node").first.click()
                        page.locator(".server-topology__identity").wait_for()
                        if case_id == "server-topology-node-remove":
                            page.get_by_role("button", name="移除节点", exact=True).first.click()
                            page.get_by_role("dialog").last.wait_for()
                    elif case_id == "server-batch-filter-selected":
                        page.get_by_role("checkbox", name="选择 Alpha").check()
                        search = page.locator(".server-dashboard-search input")
                        search.fill("Beta")
                        assert page.get_by_role("checkbox", name="选择 Alpha").count() == 0
                        search.fill("")
                        assert page.get_by_role("checkbox", name="选择 Alpha").is_checked()
                        page.get_by_text("列表", exact=True).first.click()
                        page.locator(".server-management-list-sort").first.click()
                        page.locator(".server-management-list-sort").first.click()
                        page.mouse.move(1, 1)
                    elif case_id == "server-list":
                        page.get_by_text("列表", exact=True).first.click()
                    elif case_id in {"server-security", "server-scrollback", "server-shell", "settings-local-terminal", "settings-security-actions", "settings-sync"}:
                        if case_id == "settings-sync":
                            control = page.locator(".sync-operations-card")
                        elif case_id == "server-scrollback":
                            control = page.locator(".terminal-scrollback-input")
                        else:
                            control = page.get_by_text("更换备份密码" if "security" in case_id else "恢复系统默认", exact=True).first
                        control.wait_for()
                        control.evaluate("""(el, history) => {
                            let pane = el.parentElement
                            while (pane && !(pane.scrollHeight > pane.clientHeight && /auto|scroll/.test(getComputedStyle(pane).overflowY))) pane = pane.parentElement
                            if (!pane) throw Error("Missing settings scroll region")
                            pane.scrollTop = history ? el.getBoundingClientRect().top - 166 : pane.scrollHeight
                        }""", case_id == "server-scrollback")
                    page.mouse.move(0,0)
                    page.wait_for_timeout(320)
                elif case_id.startswith("tools-"):
                    module = case_id.split("-")[1]
                    tab = ["services", "containers", "processes", "tmux"].index(module)
                    page.locator(".host-tools-modules label").nth(tab).click()
                    page.mouse.move(800, 0)
                    rows = page.locator(".host-tools-row-trigger")
                    if case_id.endswith(("-list-denied", "-list-missing")):
                        page.locator(".host-tools-content [role=alert]").wait_for()
                    else:
                        rows.nth(1).wait_for()
                    if case_id.endswith("-list-stats"):
                        page.locator(".host-tools-row-meta", has_text="1.2%").wait_for()
                        page.locator(".host-tools-controls button").last.click()
                        page.locator(".host-tools-content [role=status]", has_text="输出已截断").wait_for()
                        rows.first.click()
                    if case_id.endswith("-filter"):
                        query = {"services": "OpenSSH  server", "containers": "18 MiB", "processes": "root"}[module]
                        search = page.locator(".host-tools-controls input")
                        search.fill(query)
                        search.blur()
                        if module == "containers":
                            page.locator(".host-tools-empty").wait_for()
                        else:
                            rows.first.click()
                            page.locator(".host-tools-detail").wait_for()
                    if case_id.startswith("tools-containers-auth-"):
                        page.locator(".host-tools-access").click()
                        dialog = page.locator(".root-access-entry-modal")
                        password = dialog.locator('input[type=password]')
                        dialog.locator("input[readonly]").wait_for()
                        assert password.input_value() == "•" * 12
                        if case_id.endswith("-replace"):
                            password.focus()
                            assert password.input_value() == ""
                        if case_id.endswith(("-busy", "-failure")):
                            dialog.locator(".form-actions button").last.click()
                            if case_id.endswith("-busy"):
                                dialog.locator("[aria-busy=true]").wait_for()
                            else:
                                dialog.get_by_role("alert").wait_for()
                    if case_id.startswith("tools-tmux-attach"):
                        rows.first.click()
                        page.locator(".host-tools-detail button").click()
                        dialog = page.locator(".confirm-action-dialog")
                        dialog.wait_for()
                        if case_id.endswith(("-busy", "-error")):
                            dialog.locator("button").last.click()
                            if case_id.endswith("-busy"):
                                dialog.locator("button:disabled").first.wait_for()
                            else:
                                dialog.get_by_role("alert").wait_for()
                    if case_id.startswith("tools-containers-output-"):
                        rows.first.click()
                        detail = page.locator(".host-tools-detail")
                        selected = case_id.endswith("-selected")
                        detail.locator("button").nth(int(selected)).click()
                        pre = detail.locator("pre")
                        pre.wait_for(state="attached")
                        if case_id.endswith(("-truncated", "-failure")):
                            detail.get_by_role("alert").wait_for()
                        elif selected:
                            pre.evaluate("""el => {
                              const range = document.createRange()
                              range.setStart(el.firstChild, 0)
                              range.setEnd(el.firstChild, el.textContent.indexOf('\\n'))
                              window.getSelection().removeAllRanges()
                              window.getSelection().addRange(range)
                            }""")
                        else:
                            text = "正在读取" if case_id.endswith("-busy") else (
                                "没有匹配的记录" if case_id.endswith("-empty") else "nginx:alpine"
                            )
                            detail.locator("pre", has_text=text).wait_for()
                    if case_id.endswith(("-detail", "-logs")):
                        rows.first.click()
                        page.locator(".host-tools-detail").wait_for()
                    if case_id.endswith("-logs"):
                        page.locator(".host-tools-detail button").nth(1).click()
                        page.locator(".host-tools-detail pre", has_text="/health").wait_for()
                elif case_id.startswith("workspace-serial-"):
                    title = "清空串口" if case_id.endswith("-clear") else "复位串口"
                    page.locator(f'.serial-toolbar button[title="{title}"]').click()
                    page.locator(".confirm-action-dialog__button--secondary:focus").wait_for()
                    page.mouse.move(1, 1)
                elif case_id.startswith("workspace-close-"):
                    page.locator(".confirm-action-dialog").wait_for()
                    assert not page.locator(".confirm-action-dialog button:focus").count()
                elif case_id.startswith(("workspace-", "copilot-")):
                    if case_id == "workspace-history-conflict":
                        page.locator(".terminal-dock-actions > button").first.wait_for()
                        page.wait_for_timeout(150)
                        page.evaluate("""() => {
                          window.__previewHistory = [{command:'另一窗口的命令', createdAt:1}];
                          window.fileterm.getTerminalCommandHistory = async () => structuredClone(window.__previewHistory);
                          window.fileterm.compareAndSetTerminalCommandHistory = async (_, expected, next) => {
                            if (JSON.stringify(expected) !== JSON.stringify(window.__previewHistory)) return false;
                            window.__previewHistory = structuredClone(next); return true;
                          };
                        }""")
                        page.locator(".terminal-dock-actions > button").first.click()
                        page.locator(".terminal-dock-clear-btn").click()
                        page.locator(".status-message[role=alert]").get_by_text("历史已更改，请重试操作。", exact=True).wait_for()
                        assert page.evaluate("window.__previewHistory[0].command") == "另一窗口的命令"
                        page.locator(".terminal-dock-history-list").get_by_text("另一窗口的命令", exact=True).wait_for()
                    if case_id == "workspace-background-pending":
                        page.locator(".transfer-strip").get_by_text("更新中...", exact=True).wait_for()
                    if case_id.startswith("workspace-"):
                        expected = {"workspace-split": 2, "workspace-nested": 3}.get(case_id, 1)
                        page.locator(".xterm").nth(expected - 1).wait_for()
                        page.locator(".workspace-loading-state").first.wait_for(
                            state="visible" if case_id == "workspace-connecting" else "hidden"
                        )
                        page.wait_for_timeout(350)
                        if case_id.startswith("workspace-pane-"):
                            leaves = page.locator(".split-pane-leaf")
                            leaves.nth(1).wait_for()
                            if case_id.endswith("-divider"):
                                page.locator(".split-pane-resizer").first.hover()
                            elif case_id.endswith("-hover"):
                                leaves.first.hover()
                            else:
                                leaves.nth(1).locator(".xterm").click(button="right", modifiers=["Shift"])
                                menu = page.locator(".terminal-context-menu")
                                menu.wait_for()
                                if case_id.endswith("-search"):
                                    menu.get_by_text("查找", exact=True).first.click()
                                    page.locator(".terminal-find input").wait_for()
                                page.mouse.move(0, 0)
                            page.wait_for_timeout(350)
                        elif case_id.startswith("workspace-find-"):
                            state = case_id.split("-")[-1]
                            page.locator(".xterm").first.click(button="right", modifiers=["Shift"])
                            menu = page.locator(".terminal-context-menu")
                            menu.wait_for()
                            if state != "menu":
                                menu.get_by_text("查找", exact=True).first.click()
                                bar = page.locator(".terminal-find")
                                field = bar.locator("input")
                                field.wait_for()
                                if state == "regex":
                                    bar.locator("button[aria-pressed]").nth(0).click()
                                    bar.locator("button[aria-pressed]").nth(1).click()
                                if state != "empty":
                                    field.fill({"regex": "Ubu[a-z]+", "miss": "no-match", "hit": "Ubuntu", "clear": "Ubuntu"}[state])
                                    bar.locator(".terminal-find-status" if state == "miss" else ".terminal-find-count:not(:empty)").wait_for()
                                if state == "clear":
                                    page.locator(".xterm").first.click(button="right", modifiers=["Shift"])
                                    menu.get_by_text("清屏", exact=True).first.click()
                                    assert field.is_visible() and field.input_value() == "Ubuntu"
                                    bar.locator(".terminal-find-status").wait_for(timeout=3000)
                            page.mouse.move(0, 0)
                            page.wait_for_timeout(350)
                        elif case_id.startswith("workspace-paste-"):
                            page.locator(".xterm-helper-textarea").first.evaluate("""node => {
                              const data = new DataTransfer()
                              data.setData('text/plain', 'first\\nsecond')
                              node.dispatchEvent(new ClipboardEvent('paste', {bubbles:true, cancelable:true, clipboardData:data}))
                            }""")
                            dialog = page.locator(".confirm-action-dialog")
                            dialog.wait_for()
                            if case_id.endswith(("-timed", "-write-failed")):
                                dialog.locator("label").first.click()
                                if case_id.endswith("-write-failed"):
                                    page.evaluate("""() => {
                                      window.fileterm.writeDiagnosticLog = async (_, scope, message) => {
                                        if (scope === 'terminal:device-paste') window.pasteOutcome = message
                                      }
                                      window.fileterm.writeTerminal = async () => { throw new Error('fixture write failed') }
                                    }""")
                                    dialog.get_by_role("button", name="逐行发送", exact=True).click()
                                    dialog.wait_for(state="hidden")
                                    page.wait_for_function("() => window.pasteOutcome?.includes('outcome=write-failed written_lines=0')")
                            elif case_id.endswith("-error"):
                                dialog.get_by_role("button", name="逐行发送", exact=True).click()
                                dialog.get_by_text("未识别到交换机提示符", exact=False).wait_for()
                            page.mouse.move(0, 0)
                            page.wait_for_timeout(350)
                        elif case_id == "workspace-path-focus":
                            page.locator(".local-pane .pane-path-bar input").first.focus()
                        elif case_id == "workspace-filter-focus":
                            page.locator(".remote-pane .pane-filter-input").first.focus()
                        elif case_id == "workspace-file-mode":
                            page.locator(".file-pane-mode-select.dropdown-select-trigger").first.click()
                            page.locator(".dropdown-select-menu").wait_for()
                        elif case_id in file_menu_scenes:
                            page.locator(".remote-pane tbody tr", has_text="backup").first.click(button="right")
                            page.locator(".file-context-menu").wait_for()
                            if case_id == "workspace-file-archive":
                                page.get_by_text("下载", exact=True).last.hover()
                                page.get_by_text("压缩下载", exact=True).hover()
                                page.get_by_text("系统下载目录", exact=True).wait_for()
                            elif case_id == "workspace-file-upload":
                                page.get_by_text("上传", exact=True).last.hover()
                                page.get_by_text("打包上传", exact=True).nth(1).wait_for()
                        elif case_id == "workspace-sftp":
                            page.locator(".remote-capability-panel summary").click()
                            page.locator(".remote-capability-panel__body").wait_for()
                        elif case_id.startswith("workspace-send-"):
                            page.locator(".command-folder-tab-temporary").click()
                            page.locator(".session-send-target-picker .custom-select-trigger").click()
                            page.locator(".custom-select-dropdown").wait_for()
                            if case_id in ("workspace-send-selected", "workspace-send-split"):
                                page.locator(".custom-select-dropdown .custom-select-option").nth(2).click()
                                page.locator(".session-send-target-item").first.click()
                                page.locator(".session-send-target-item.is-checked").wait_for()
                                if case_id == "workspace-send-split":
                                    assert page.locator(".session-send-target-item").count() == 1
                                    assert page.locator(".xterm").count() == 2
                    if case_id.startswith("copilot-review-"):
                        actions = page.locator(".ai-copilot-tool-approval-actions button")
                        approve = actions.last
                        approve.wait_for()
                        assert approve.is_disabled()
                        if not case_id.endswith("-pending"):
                            page.locator(".ai-copilot-tool-risk-ack").click()
                            assert approve.is_enabled()
                        if case_id.endswith("-busy"):
                            approve.click()
                            assert actions.count() == 3
                            assert all(button.is_disabled() for button in actions.all())
                    elif case_id.startswith("copilot-") or case_id == "workspace-ai":
                        page.locator(".ai-copilot-conversation-back").click()
                        if case_id == "copilot-delete":
                            page.locator(".ai-copilot-conversation-list-item-delete").press("Enter")
                        elif case_id == "copilot-history-empty":
                            page.locator(".ai-copilot-conversation-search input").fill("missing")
                            page.locator(".ai-copilot-conversation-list-empty").wait_for()
                        elif case_id != "copilot-history":
                            page.locator(".ai-copilot-conversation-list-item-open").click()
                            page.locator(".ai-copilot-panel pre").first.wait_for()
                            if case_id == "copilot-context-on":
                                page.evaluate("""() => {
                                    const api = window.fileterm
                                    api.setAiContextAttach = async input => ({...await api.getAiCopilotModeState(), ...input})
                                }""")
                                page.locator(".ai-copilot-context-switch").click()
                                page.locator('.ai-copilot-context-switch[aria-pressed="true"]').wait_for()
                            elif case_id == "copilot-orphan":
                                page.evaluate("""() => {
                                    window.fileterm.listAiProviders = async () => []
                                    window.dispatchEvent(new Event("fileterm:ai-providers-changed"))
                                }""")
                                page.locator(".ai-copilot-setup").wait_for()
                                assert page.locator(".ai-copilot-panel textarea").is_disabled()
                            elif case_id.startswith("copilot-stream-"):
                                page.evaluate("""async () => {
                                    const api = window.fileterm
                                    const saved = await api.getAiConversation("demo")
                                    let emit
                                    const start = (id, onEvent) => {
                                        emit = onEvent
                                        emit({type:"started", requestId:id, messageId:"assistant-1"})
                                        emit({type:"text-delta", text:"正在分析目录用量…"})
                                        return {requestId:id, conversationId:saved.id, userMessageId:"user-1", assistantMessageId:"assistant-1"}
                                    }
                                    api.startAiChat = async (input, onEvent) => {
                                        const messages = [...saved.messages, {id:"user-1", role:"user", content:input.userMessage, createdAt:saved.updatedAt}]
                                        api.getAiConversation = async () => ({...saved, messages, messageCount:messages.length})
                                        return start("initial", onEvent)
                                    }
                                    window.interruptChat = () => emit({type:"error", code:"AI_PROVIDER_TIMEOUT", message:"生成中断，请检查连接后重试。", retryable:true})
                                    api.retryAiChat = async (input, onEvent) => {
                                        if (input.conversationId !== saved.id || input.userMessage) throw Error("Unexpected retry")
                                        return start("retry", onEvent)
                                    }
                                    api.cancelAiChat = async id => {
                                        if (id !== "retry") throw Error("Unexpected request")
                                        emit({type:"error", code:"AI_REQUEST_CANCELLED", message:"cancelled", retryable:false})
                                    }
                                }""")
                                composer = page.locator(".ai-copilot-panel textarea")
                                composer.fill("哪些目录占用最多？")
                                page.locator(".ai-copilot-composer-send").click()
                                partial = page.get_by_text("正在分析目录用量…", exact=True)
                                partial.first.wait_for()
                                page.evaluate("window.interruptChat()")
                                retry = page.locator(".ai-copilot-stream-error button")
                                retry.wait_for()
                                partial.first.wait_for(state="hidden")
                                if case_id != "copilot-stream-error":
                                    retry.click()
                                    partial.first.wait_for()
                                    assert retry.count() == 0
                                    if case_id == "copilot-stream-stop":
                                        page.locator(".ai-copilot-composer-send.is-stop").click()
                                        partial.first.wait_for(state="hidden")
                                        assert page.locator(".ai-copilot-stream-error").count() == 0
                                assert page.get_by_text("哪些目录占用最多？", exact=True).count() == 1
                            elif case_id == "copilot-delete-current":
                                page.get_by_role("button", name="删除本地对话", exact=True).first.click()
                                page.locator(".ai-copilot-conversation-delete-confirm").wait_for()
                            elif case_id == "copilot-delete-message":
                                page.locator(".ai-copilot-message-delete-button").first.press("Enter")
                    if case_id not in {"workspace-file-archive", "workspace-file-upload"}:
                        page.mouse.move(800, 0)
                    if case_id == "workspace-file-mode":
                        page.locator(".dropdown-select-menu button").nth(1).hover()
                    if case_id == "workspace-process-tip":
                        page.locator(".process-hover-detail").first.hover()
                        page.locator(".metric-hover-detail-tooltip").wait_for()
                elif case_id.startswith("session-"):
                    page.locator(".workspace-loading-state").first.wait_for(state="hidden")
                    if case_id.startswith("session-command-param"):
                        index = 2 if case_id.endswith("-blocked") else 1 if case_id.endswith("-many") else 0
                        page.locator(".command-template-select").nth(index).click()
                        field = page.locator(".command-param-chip input").first
                        field.wait_for()
                        if case_id.endswith("-blocked"):
                            assert page.locator(".command-template-pane-head .command-pane-actions button.primary-button").is_disabled()
                        if case_id.endswith(("-focus", "-clear")):
                            field.fill("100")
                            clear = page.locator(".command-param-chip-clear")
                            clear.wait_for()
                            if case_id.endswith("-clear"):
                                clear.click()
                                clear.wait_for(state="hidden")
                        page.mouse.move(0, 0)
                        page.wait_for_timeout(400)
                    if case_id == "session-command-list":
                        page.locator(".command-template-select").nth(1).wait_for(state="visible")
                    if case_id.startswith("session-tunnel-delete-"):
                        page.locator(".ssh-tunnel-row button.danger").first.click()
                        dialog = page.locator(".confirm-action-dialog")
                        dialog.wait_for()
                        if not case_id.endswith("-confirm"):
                            dialog.locator(".confirm-action-dialog__footer button").last.click()
                            if case_id.endswith("-busy"):
                                page.locator('.confirm-action-dialog[aria-busy="true"]').wait_for()
                            else:
                                dialog.locator(".modal-error").wait_for()
                        page.mouse.move(0, 0)
                    if case_id == "session-tunnel-list":
                        page.locator(".ssh-tunnel-row").nth(1).wait_for(state="visible")
                    if case_id == "session-temporary":
                        page.locator(".command-folder-tab-temporary").click()
                        page.locator(".command-temporary-history").wait_for(state="visible")
                elif case_id in {"bookmarks", "bookmarks-saved", "bookmarks-remove-busy", "bookmarks-remove-failed"}:
                    page.locator(".path-bookmarks-trigger").click()
                    page.locator(".path-bookmarks-dialog").wait_for(state="visible")
                    page.wait_for_timeout(100)
                    if case_id.startswith("bookmarks-remove-"):
                        page.locator(".path-bookmarks-delete-btn").first.click()
                        dialog = page.locator(".confirm-action-dialog")
                        dialog.locator(".confirm-action-dialog__button--danger").click()
                        if case_id.endswith("-busy"):
                            dialog.locator(".confirm-action-dialog__button--danger:disabled").wait_for()
                        else:
                            dialog.locator("[role=alert]").wait_for()
                elif case_id == "runtime-tunnel":
                    page.locator(".ssh-tunnel-empty button").click()
                    page.locator(".ssh-tunnel-dialog").wait_for(state="visible")
                elif case_id.startswith("ssh-login"):
                    show_login_case(page, case_id.removeprefix("ssh-login-"))
                elif case_id.startswith("auth-"):
                    show_auth_case(page, case_id)
                elif case_id.startswith("profile-"):
                    show_profile_case(page, case_id)
                elif case_id == "connection-saved":
                    page.locator(".ssh-actions .primary-button").click()
                    page.mouse.move(0, 0)
                    page.locator(".connection-test-feedback").wait_for()
                elif case_id in {"connection-test-error", "connection-confirmation-timeout"}:
                    page.locator(".connection-error-bubble").wait_for()
                elif case_id == "connection-network":
                    page.locator(".ssh-modal-nav button").filter(has_text="网络与代理").click()
                    page.locator(".ssh-modal-nav button.active").filter(has_text="网络与代理").wait_for()
                elif case_id == "call-detail":
                    page.locator(".mcp-call-log-row").wait_for(state="visible")
                    page.locator(".mcp-call-log-row").click()
                    page.locator(".mcp-call-log-dialog").wait_for(state="visible")
                elif case_id == "batch-preview-resolved":
                    inputs = page.locator(".server-command-batch-field input")
                    inputs.nth(0).fill("$1 [p#3]")
                    inputs.nth(1).fill("three")
                elif case_id == "batch-history":
                    page.locator(".server-command-batch-results").wait_for(state="visible")
                elif case_id.startswith("sockets-"):
                    page.locator(".network-connections-status").wait_for()
                    if case_id not in {"sockets-loading", "sockets-disconnected"}:
                        page.wait_for_function("() => !document.querySelector('.network-connections-refresh')?.disabled")
                    if case_id in {"sockets-listeners", "sockets-masked", "sockets-netstat", "sockets-narrow"}:
                        page.locator(".network-connections-selected-endpoint").wait_for()
                elif case_id.startswith("process-"):
                    page.locator(".process-workspace").wait_for()
                    if case_id in {"process-filter", "process-empty"}:
                        search = page.locator(".process-workspace input")
                        search.fill("deploy" if case_id == "process-filter" else "missing")
                        search.blur()
                    if case_id in {"process-selected", "process-narrow"}:
                        page.locator(".process-command-detail").wait_for()
                elif case_id in {"network-toolbar", "network-toolbar-hover"}:
                    refresh = page.locator(".network-connections-refresh")
                    page.wait_for_function("() => !document.querySelector('.network-connections-refresh')?.disabled")
                    if case_id.endswith("-hover"):
                        refresh.hover()
                        page.wait_for_timeout(180)
                elif case_id.startswith("file-editor-read-"):
                    retry = page.get_by_label("重新按编码打开", exact=True)
                    retry.wait_for()
                    assert retry.is_disabled() == case_id.endswith("-busy")
                    assert page.locator(".monaco-editor").count() == 0
                    if case_id.endswith("-options"):
                        retry.click()
                        options = page.locator(".dropdown-select-menu button")
                        options.first.wait_for()
                        assert options.count() == 16
                elif case_id.startswith("file-editor"):
                    page.locator(".file-editor-modal .monaco-editor").wait_for(state="visible")
                    if case_id.startswith("file-editor-find"):
                        partial_selection = case_id.endswith("-partial")
                        scoped = case_id.endswith("-scope") or partial_selection
                        if scoped:
                            page.locator(".file-editor-modal .monaco-editor .view-lines").first.click()
                            if partial_selection:
                                page.keyboard.press("ControlOrMeta+a")
                                page.keyboard.press("ArrowLeft")
                                page.keyboard.press("Shift+ArrowDown")
                            else:
                                page.keyboard.press("ControlOrMeta+a")
                        page.locator(".file-editor-menubar-button").nth(2).click()
                        replace = scoped or case_id.endswith(("-replace", "-applied"))
                        page.locator(".file-editor-menubar .file-editor-menu button").nth(int(replace)).click()
                        field = page.locator(".find-widget .monaco-findInput .input").first
                        field.wait_for()
                        if scoped:
                            scope = page.locator(".find-widget .codicon-find-selection").first
                            scope.click()
                            assert scope.get_attribute("aria-checked") == "true"
                            if partial_selection:
                                field.fill("e")
                                page.locator(".find-widget .matchesCount").filter(has_text="of 2").wait_for()
                            else:
                                field.fill("host")
                                page.locator(".find-widget .codicon-preserve-case").first.click()
                                page.locator(".find-widget .replace-part .input").first.fill("address")
                        elif case_id.endswith("-applied"):
                            field.fill("0")
                            page.locator(".find-widget .matchesCount").filter(has_text="of 6").wait_for()
                            page.locator(".find-widget .replace-part .input").first.fill("1")
                            page.locator(".find-widget .codicon-find-replace-all").first.click()
                            page.locator(".file-editor-window .view-lines").filter(has_text="1.1.1.1").first.wait_for()
                            page.locator(".find-widget .matchesCount").filter(has_text="No results").wait_for()
                        elif case_id.endswith("-range"):
                            page.locator(".find-widget .codicon-regex").first.click()
                            field.fill(r"[a-\d]")
                            page.get_by_text("Invalid character class", exact=False).first.wait_for()
                        elif case_id.endswith("-escape"):
                            page.locator(".find-widget .codicon-regex").first.click()
                            field.fill(r"[\x70-\x72]ort:")
                            page.locator(".find-widget .matchesCount").filter(has_text="of 1").wait_for()
                        elif case_id.endswith("-class"):
                            page.locator(".find-widget .codicon-regex").first.click()
                            field.fill(r"p[o&&x]rt:")
                            page.locator(".find-widget .matchesCount").filter(has_text="of 1").wait_for()
                        elif case_id.endswith("-optional"):
                            page.locator(".find-widget .codicon-regex").first.click()
                            field.fill(r"(?:(host)|port)\1:")
                            page.locator(".find-widget .matchesCount").filter(has_text="of 1").wait_for()
                        elif case_id.endswith("-flags"):
                            page.locator(".find-widget .codicon-regex").first.click()
                            field.fill("(?i)host")
                            page.get_by_text("Invalid group", exact=False).first.wait_for()
                        elif case_id.endswith("-assertion"):
                            page.locator(".find-widget .codicon-regex").first.click()
                            field.fill(r"(?<=0)\.(0)\.\1")
                            page.locator(".find-widget .matchesCount").filter(has_text="of 1").wait_for()
                        elif case_id.endswith("-zero"):
                            page.locator(".find-widget .codicon-regex").first.click()
                            field.fill("^")
                            page.locator(".find-widget .matchesCount").filter(has_text="of 7").wait_for()
                        elif case_id.endswith("-invalid"):
                            page.locator(".find-widget .codicon-regex").first.click()
                            field.fill("[")
                        else:
                            field.fill("missing" if case_id.endswith("-missing") else "host")
                        page.mouse.move(1, 1)
                        page.wait_for_timeout(350)
                    if case_id.startswith("file-editor-goto"):
                        page.locator(".file-editor-menubar-button").nth(2).click()
                        page.locator(".file-editor-menubar .file-editor-menu button").last.click()
                        field = page.locator(".quick-input-widget input").first
                        field.wait_for()
                        if case_id.endswith("-line"):
                            field.fill(":3:5")
                        if case_id.endswith("-offset"):
                            field.fill("::10")
                        page.mouse.move(1, 1)
                        page.wait_for_timeout(250)
                    if case_id in ("file-editor-menu-file", "file-editor-menu-edit", "file-editor-menu-search", "file-editor-menu-preferences"):
                        kind = case_id.split("-")[-1]
                        page.locator(".file-editor-menubar-button").nth(["file", "edit", "search", "preferences"].index(kind)).click()
                        items = page.locator(".file-editor-menubar .file-editor-menu button")
                        items.first.wait_for()
                        assert items.count() == {"file": 2, "edit": 5, "search": 3, "preferences": 4}[kind]
                        if kind == "file":
                            assert items.last.is_disabled()
                        page.mouse.move(1, 1)
                    elif case_id.startswith("file-editor-menu-"):
                        kind = case_id.split("-")[-1]
                        page.locator(".file-editor-status-button").nth(["ending", "encoding", "language"].index(kind)).click()
                        items = page.locator(".file-editor-status-menu .file-editor-menu button")
                        items.first.wait_for()
                        assert items.count() >= 2
                        if kind == "encoding":
                            assert items.count() == 15 and items.first.is_disabled()
                        page.mouse.move(1, 1)
                    if case_id.endswith("-discard"):
                        page.locator(".confirm-action-dialog").wait_for()
                    if case_id.endswith("-saving"):
                        assert page.locator(".file-editor-status-pill").is_disabled()
                    page.wait_for_timeout(250)
                elif case_id in {"close-confirm-hover", "close-confirm-danger-hover"}:
                    selector = (
                        ".confirm-action-dialog__button--danger"
                        if case_id.endswith("danger-hover")
                        else ".confirm-action-dialog__button--secondary"
                    )
                    page.locator(selector).hover()
                    page.wait_for_timeout(180)

                if case_id.startswith("tools-"):
                    page.mouse.move(800, 0)
                locator = page.locator(capture_targets[case_id]).first
                try:
                    locator.wait_for(state="visible")
                except PlaywrightTimeoutError:
                    root_html = page.locator("#root").inner_html()
                    print(f"[capture target missing] {case_id}: {root_html[:1200]}", flush=True)
                    raise
                locator.evaluate(
                    "element => Promise.all(element.getAnimations({subtree:true})"
                    ".filter(animation => animation.effect?.getComputedTiming().iterations !== Infinity)"
                    ".map(animation => animation.finished.catch(() => undefined)))"
                )
                image_path = output_dir / f"{case_id}.png"
                entry = collect_dialog_metrics(locator)
                if case_id.startswith("ssh-login") or case_id in ("auth-ssh-migrate", "auth-ssh-keynote"):
                    page.screenshot(path=str(image_path), animations="disabled")
                else:
                    locator.screenshot(path=str(image_path), animations="disabled")
                if case_id == "proxy-test-target":
                    page.locator(".proxy-edit-modal button.flat-button[aria-busy]").click()
                    page.wait_for_function("window.__previewProxyTest?.target === 'example.test:443'")
                    page.locator(".proxy-result-detail").wait_for()
                    page.evaluate("""([mode, shape]) => {
                      window.__previewProxy = {id:'saved', name:'Saved', type:'socks5', host:'proxy.test', port:1080, username:'user', hasPassword:true};
                      window.__previewProxyTest = null;
                      window.renderPreview('proxy-test-target', mode, shape);
                    }""", [mode, shape])
                    page.locator(".proxy-edit-modal .ssh-modal-nav button").nth(2).click()
                    page.locator(".proxy-edit-modal input[placeholder*='github.com']").fill("example.test:443")
                    page.locator(".proxy-edit-modal button.flat-button[aria-busy]").click()
                    page.wait_for_function("window.__previewProxyTest?.id === 'saved'")
                    assert page.evaluate("window.__previewProxyTest.username") == "user"
                    page.locator(".proxy-edit-modal .ssh-modal-nav button").first.click()
                    page.locator(".proxy-edit-modal .ssh-grid-general input").nth(1).fill("changed.test")
                    page.locator(".proxy-edit-modal .ssh-modal-nav button").nth(2).click()
                    page.locator(".proxy-edit-modal button.flat-button[aria-busy]").click()
                    page.wait_for_function("window.__previewProxyTest?.host === 'changed.test'")
                    assert page.evaluate("window.__previewProxyTest.id == null")
                if case_id == "session-temporary":
                    page.evaluate("""() => {
                      window.__previewHistory = [{command:'另一窗口的命令', createdAt:1}];
                      window.__historyErrors = [];
                      window.addEventListener('fileterm:command-history-error', e => window.__historyErrors.push(e.detail));
                      window.fileterm.getTerminalCommandHistory = async () => structuredClone(window.__previewHistory);
                      window.fileterm.compareAndSetTerminalCommandHistory = async (_, expected, next) => {
                        if (JSON.stringify(expected) !== JSON.stringify(window.__previewHistory)) return false;
                        window.__previewHistory = structuredClone(next); return true;
                      };
                    }""")
                    editor = page.locator(".command-temporary-editor textarea")
                    editor.fill("待保存草稿")
                    page.locator(".command-pane-edit-actions button").nth(1).click()
                    page.wait_for_function("window.__historyErrors.includes('历史已更改，请重试操作。')")
                    assert page.evaluate("window.__previewHistory[0].command") == "另一窗口的命令"
                    page.locator(".command-temporary-history").get_by_text("另一窗口的命令", exact=True).wait_for()
                    assert editor.input_value() == "待保存草稿" and not editor.is_disabled()
                    send = page.locator(".command-pane-head .primary-button")
                    editor.fill("first pending")
                    send.click()
                    assert send.get_attribute("aria-busy") == "true"
                    page.evaluate("window.dispatchEvent(new Event('preview-switch-history-tab'))")
                    send.wait_for(state="visible")
                    page.wait_for_function("document.querySelector('.command-pane-head .primary-button').getAttribute('aria-busy') === 'false'")
                    editor.fill("second pending")
                    send.click()
                    page.evaluate("window.dispatchEvent(new Event('preview-send-complete:first pending'))")
                    page.wait_for_function("window.__previewHistory[0]?.command === 'first pending'")
                    assert editor.input_value() == "second pending"
                    assert send.get_attribute("aria-busy") == "true"
                    page.evaluate("window.dispatchEvent(new Event('preview-send-complete:second pending'))")
                    page.wait_for_function("window.__previewHistory[0]?.command === 'second pending'")
                    assert page.evaluate("window.__previewHistory.map(entry => entry.command)") == ["second pending", "first pending", "另一窗口的命令"]
                    assert editor.input_value() == "second pending"
                    page.evaluate("""() => {
                      window.fileterm.compareAndSetTerminalCommandHistory = (_, expected, next) => new Promise(resolve => {
                        window.__historyRelease = () => {
                          const matches = JSON.stringify(expected) === JSON.stringify(window.__previewHistory);
                          if (matches) window.__previewHistory = structuredClone(next);
                          resolve(matches);
                        };
                      });
                    }""")
                    editor.fill("save then edit")
                    page.locator(".command-pane-edit-actions button").nth(1).click()
                    page.wait_for_function("typeof window.__historyRelease === 'function'")
                    editor.fill("save then edit ")
                    page.evaluate("window.__historyRelease()")
                    page.wait_for_function("window.__previewHistory[0]?.command === 'save then edit'")
                    assert editor.input_value() == "save then edit " and not editor.is_disabled()
                    assert editor.get_attribute("readonly") is None
                    page.evaluate("() => { window.fileterm.compareAndSetTerminalCommandHistory = async () => { throw new Error('storage failed') } }")
                    editor.fill("unsaved after failure")
                    page.locator(".command-pane-edit-actions button").nth(1).click()
                    page.wait_for_function("window.__historyErrors.includes('无法保存命令历史，请重试。')")
                    assert editor.input_value() == "unsaved after failure" and editor.get_attribute("readonly") is None
                    assert page.evaluate("window.__previewHistory[0].command") == "save then edit"
                if case_id == "workspace-send-split":
                    dock = page.locator(".terminal-dock-input-shell textarea")
                    dock.fill("unavailable")
                    dock.press("Enter")
                    page.locator(".status-message[role=alert]").wait_for(timeout=3000)
                    assert dock.input_value() == "unavailable"
                    dock.fill("in flight")
                    dock.press("Enter")
                    dock.fill("new draft")
                    dock.blur()
                    page.evaluate("window.dispatchEvent(new Event('preview-send-complete'))")
                    page.wait_for_function("document.activeElement.matches('.terminal-dock-input-shell textarea')")
                    assert dock.input_value() == "new draft"
                    dock.press("Enter")
                    page.evaluate("window.dispatchEvent(new Event('preview-send-complete'))")
                    page.wait_for_function("document.querySelector('.terminal-dock-input-shell textarea').value === ''", timeout=3000)
                    page.evaluate("""() => {
                      window.__previewHistory = [{command:'另一窗口的命令', createdAt:1}];
                      window.__historyErrors = [];
                      window.addEventListener('fileterm:command-history-error', e => window.__historyErrors.push(e.detail));
                      window.fileterm.getTerminalCommandHistory = async () => structuredClone(window.__previewHistory);
                      window.fileterm.compareAndSetTerminalCommandHistory = async (_, expected, next) => {
                        if (JSON.stringify(expected) !== JSON.stringify(window.__previewHistory)) return false;
                        window.__previewHistory = structuredClone(next); return true;
                      };
                    }""")
                    dock.fill("sent but stale")
                    dock.press("Enter")
                    page.evaluate("window.dispatchEvent(new Event('preview-send-complete'))")
                    page.wait_for_function("window.__historyErrors.includes('命令已发送，但历史未保存，请勿重复发送。')")
                    assert page.evaluate("window.__previewHistory[0].command") == "另一窗口的命令"
                    page.evaluate("() => { window.fileterm.compareAndSetTerminalCommandHistory = async () => { throw new Error('storage failed') } }")
                    page.mouse.click(10, 10)
                    page.locator(".terminal-dock-actions > button").first.click()
                    page.locator(".terminal-dock-clear-btn").click()
                    page.wait_for_function("window.__historyErrors.includes('无法保存命令历史，请重试。')")
                    page.locator(".terminal-dock-history-list").get_by_text("另一窗口的命令", exact=True).wait_for()
                if case_id == "workspace-find-clear":
                    field.fill("demo")
                    bar.locator(".terminal-find-count:not(:empty)").wait_for(timeout=3000)
                    assert not bar.locator(".terminal-find-status").is_visible()
                metrics.append(
                    {
                        "id": case_id,
                        "title": titles.get(case_id, case_id),
                        "variant": mode,
                        "shape": shape,
                        "target": capture_targets[case_id],
                        **entry,
                        "viewport": viewport,
                    }
                )
            print(f"Captured {mode} / {shape}: {len(inventory)} images", flush=True)

    for mode in ([] if partial else ["dark", "light"]):
        for shape in ["pill", "classic"]:
            gallery = browser.new_page(viewport={"width": 1600, "height": 1000}, device_scale_factor=1)
            gallery.goto(f"{base}/preview/index.html?theme={mode}&shape={shape}", wait_until="domcontentloaded")
            gallery.evaluate(
                "async () => {"
                "document.querySelectorAll('img').forEach(image => image.loading = 'eager');"
                "await Promise.all(Array.from(document.images, image => image.decode().catch(() => undefined)));"
                "await document.fonts.ready; return true;"
                "}"
            )
            suffix = "" if shape == "pill" else "-classic"
            gallery.screenshot(
                path=str(preview_dir / f"overview-{mode}{suffix}.png"),
                full_page=True,
                animations="disabled",
            )
            gallery.close()

    browser.close()

expected_count = len(inventory) * 4
if len(metrics) != expected_count:
    raise RuntimeError(f"Expected {expected_count} metrics entries, got {len(metrics)}")
if errors:
    raise RuntimeError("Browser page errors: " + "; ".join(errors))

metrics_path = preview_dir / "metrics.json"
if partial and metrics_path.exists():
    existing_metrics = json.loads(metrics_path.read_text(encoding="utf-8"))
    captured_ids = set(inventory)
    metrics = [entry for entry in existing_metrics if entry["id"] not in captured_ids] + metrics
expected_keys = {
    (case_id, variant, shape)
    for case_id in full_inventory
    for variant in ("dark", "light")
    for shape in ("pill", "classic")
}
actual_keys = {(entry["id"], entry["variant"], entry["shape"]) for entry in metrics}
if expected_keys != actual_keys or len(metrics) != len(actual_keys):
    raise RuntimeError(
        f"Preview metrics do not match index.html. Missing {sorted(expected_keys - actual_keys)}, "
        f"unexpected {sorted(actual_keys - expected_keys)}, duplicates {len(metrics) - len(actual_keys)}"
    )
metrics_path.write_text(json.dumps(metrics, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
print(f"Captured {expected_count} renderer previews.")

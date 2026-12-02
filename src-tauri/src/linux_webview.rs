use gtk::prelude::*;
use std::{cell::Cell, rc::Rc};
use webkit2gtk::{
    PermissionRequestExt, SettingsExt, UserMediaPermissionRequest, UserMediaPermissionRequestExt,
    WebView, WebViewExt,
};

fn dashboard_origin(view: &WebView) -> bool {
    let Some(url) = view.uri().and_then(|uri| reqwest::Url::parse(&uri).ok()) else {
        return false;
    };
    url.host_str() == Some("localhost")
        && ((url.scheme() == "tauri" && url.port().is_none())
            || (cfg!(debug_assertions) && url.scheme() == "http" && url.port() == Some(5173)))
}

// WebKitGTK disables MediaStream by default and denies capture when the embedding
// application does not handle the request. Ask once per session on first use.
pub(super) fn enable_microphone(view: &WebView) {
    if let Some(settings) = WebViewExt::settings(view) {
        settings.set_enable_media_stream(true);
    }
    let allowed = Rc::new(Cell::new(false));
    view.connect_permission_request(move |view, request| {
        let Some(media) = request.downcast_ref::<UserMediaPermissionRequest>() else {
            return false;
        };
        let display = media.find_property("is-for-display-device").is_some()
            && media.property::<bool>("is-for-display-device");
        if !dashboard_origin(view)
            || !media.is_for_audio_device()
            || media.is_for_video_device()
            || display
        {
            request.deny();
            return true;
        }
        if allowed.get() {
            request.allow();
            return true;
        }
        let parent = view
            .toplevel()
            .and_then(|widget| widget.downcast::<gtk::Window>().ok());
        let dialog = gtk::MessageDialog::new(
            parent.as_ref(),
            gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
            gtk::MessageType::Question,
            gtk::ButtonsType::None,
            "Darf Dashbohub für die Sprachsteuerung in dieser Sitzung das Mikrofon verwenden?",
        );
        dialog.add_button("Ablehnen", gtk::ResponseType::Cancel);
        dialog.add_button("Mikrofon erlauben", gtk::ResponseType::Accept);
        let allowed = Rc::clone(&allowed);
        let request = request.clone();
        let view = view.downgrade();
        dialog.connect_response(move |dialog, response| {
            if response == gtk::ResponseType::Accept
                && view.upgrade().is_some_and(|view| dashboard_origin(&view))
            {
                allowed.set(true);
                request.allow();
            } else {
                request.deny();
            }
            dialog.close();
        });
        dialog.show();
        true
    });
}

// The panel's notifications go through this worker, the only way phones show them; it caches and
// intercepts nothing. A click brings the panel back, or opens it.
self.addEventListener('notificationclick', (event) => {
    event.notification.close();
    event.waitUntil(
        self.clients.matchAll({ type: 'window', includeUncontrolled: true }).then((windows) => {
            const open = windows.find((client) => 'focus' in client);
            return open ? open.focus() : self.clients.openWindow('/');
        }),
    );
});

# Sourced by runit stage 1 after the local filesystems are mounted.
if [ -z "$IS_CONTAINER" ] && [ -f /var/lib/conchy-battery/limit ]; then
    /usr/local/bin/conchy-battery restore || msg_warn "Battery threshold could not be restored"
fi

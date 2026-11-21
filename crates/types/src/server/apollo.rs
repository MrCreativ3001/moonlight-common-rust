use bitflags::bitflags;

// Apollo Permissions
bitflags! {
    /// The permissions of a client: https://github.com/ClassicOldSong/Apollo/blob/a40b179886856bba1dfe311f430a25b9f3c44390/src/crypto.h#L42-L74
    #[derive(Debug, Clone, PartialEq)]
    pub struct ApolloPermissions: u32 {
        const _RESERVED = 0b00000001;

        const _INPUT           = Self::_RESERVED.bits() << 8;
        #[allow(clippy::identity_op)]
        const INPUT_CONTROLLER = Self::_INPUT.bits() << 0;
        const INPUT_TOUCH      = Self::_INPUT.bits() << 1;
        const INPUT_PEN        = Self::_INPUT.bits() << 2;
        const INPUT_MOUSE      = Self::_INPUT.bits() << 3;
        const INPUT_KEYBOARD        = Self::_INPUT.bits() << 4;
        const _ALL_INPUTS      = Self::INPUT_CONTROLLER.bits() | Self::INPUT_TOUCH.bits() | Self::INPUT_PEN.bits() | Self::INPUT_MOUSE.bits() | Self::INPUT_KEYBOARD.bits();

        const _OPERATION       = Self::_INPUT.bits() << 8;
        #[allow(clippy::identity_op)]
        const CLIPBOARD_SET    = Self::_OPERATION.bits() << 0;
        const CLIPBOARD_READ   = Self::_OPERATION.bits() << 1;
        const FILE_UPLOAD      = Self::_OPERATION.bits() << 2;
        const FILE_DOWNLOAD    = Self::_OPERATION.bits() << 3;
        const SERVER_COMMAND   = Self::_OPERATION.bits() << 4;
        const _ALL_OPERATIONS  = Self::CLIPBOARD_SET.bits() | Self::CLIPBOARD_READ.bits() | Self::FILE_UPLOAD.bits() | Self::FILE_DOWNLOAD.bits() | Self::SERVER_COMMAND.bits();

        const _ACTION          = Self::_OPERATION.bits() << 8;
        #[allow(clippy::identity_op)]
        const LIST             = Self::_ACTION.bits() << 0;
        const VIEW             = Self::_ACTION.bits() << 1;
        const LAUNCH           = Self::_ACTION.bits() << 2;
        const _ALLOW_VIEW      = Self::VIEW.bits() | Self::LAUNCH.bits();
        const _ALL_ACTIONS     = Self::LIST.bits() | Self::VIEW.bits() | Self::LAUNCH.bits();

        const _DEFAULT         = Self::VIEW.bits() | Self::LIST.bits();
        const _NO              = 0;
        const _ALL             = Self::_ALL_INPUTS.bits() | Self::_ALL_OPERATIONS.bits() | Self::_ALL_ACTIONS.bits();
    }
}

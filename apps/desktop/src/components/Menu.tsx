import { MenuContent as UiMenuContent, MenuItem as UiMenuItem, MenuSeparator as UiMenuSeparator } from "@ui-sdk/solid/menu";
import { POPUP, POPUP_ITEM } from "./popup";
import { styled } from "./styled";

export { Menu, MenuTrigger } from "@ui-sdk/solid/menu";

export const MenuContent = styled(UiMenuContent, POPUP);
export const MenuItem = styled(UiMenuItem, POPUP_ITEM);
export const MenuSeparator = styled(UiMenuSeparator, "mx-3 my-1.5");

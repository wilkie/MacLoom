//! Each trap's function, by trap word, and the conventions they are called
//! by.
//!
//! A Toolbox trap is Pascal's: room for the result pushed first, then the
//! arguments left to right, so the first argument is deepest. `Args` reads
//! them in the order they are declared, as WinLoom's does; the bytes popped
//! are `KEPT`'s, and the answer is put in the room left for it.
//!
//! An OS trap takes its arguments in A0 and D0 and answers in D0 (and A0),
//! its function given the registers and the trap word's flag bits.
//!
//! A trap `KEPT` names but no function answers is a stub: its arguments are
//! popped and nought answered, and it is counted (`Mac::stubbed`). A trap
//! `KEPT` does not name stops the run (`Stop::Unimplemented`).

use crate::mac::{Mac, Stop};
use crate::managers::{
    control, dialog, event, file, memory, menu, quickdraw, resource, segment, text, textedit,
    trap_manager, window,
};
use crate::traps::{Convention, KEPT, TOOLBOX_ENTRIES, Trap};

/// A Toolbox trap's arguments, read first declared first.
#[derive(Debug)]
pub struct Args {
    sp: u32,
    /// Bytes of arguments not yet read, from the top of the stack.
    left: u32,
}

impl Args {
    /// Arguments `bytes` long, from `sp` -- for a trap that finds its own
    /// by a selector (`_TEDispatch`).
    pub(crate) fn at(sp: u32, bytes: u32) -> Self {
        Self { sp, left: bytes }
    }

    pub fn word(&mut self, mac: &Mac) -> u16 {
        self.left -= 2;
        mac.word(self.sp + self.left)
    }

    /// A Pascal Boolean: its word's high byte. The low byte is whatever the
    /// caller's `MOVE.B` left there -- a `false` with a set low byte read
    /// as true kept an invisible window visible [measured: `wincalls`].
    pub fn boolean(&mut self, mac: &Mac) -> bool {
        self.word(mac) >> 8 != 0
    }

    /// The stack as the call left it: its arguments' top, the first popped.
    pub fn sp(&self) -> u32 {
        self.sp
    }

    pub fn signed(&mut self, mac: &Mac) -> i16 {
        self.word(mac) as i16
    }

    pub fn long(&mut self, mac: &Mac) -> u32 {
        self.left -= 4;
        mac.long(self.sp + self.left)
    }
}

/// What a Toolbox function answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Nothing,
    /// A Pascal Boolean: the high byte of its word.
    Boolean(bool),
    Word(u16),
    Long(u32),
}

pub type Toolbox = fn(&mut Mac, &mut Args) -> Result<Answer, Stop>;
pub type Os = fn(&mut Mac, flags: u8) -> Result<(), Stop>;

/// The function answering a Toolbox trap, by number.
#[allow(clippy::too_many_lines)] // a table, one line a trap
fn toolbox(number: u16) -> Option<Toolbox> {
    Some(match number {
        0x01F => resource::get1_resource,
        0x03D => crate::managers::testyle::te_dispatch,
        0x017 => quickdraw::copy_mask,
        0x1DD => textedit::te_scroll,
        0x03E => crate::managers::testyle::te_styl_new,
        0x020 => resource::get1_named_resource,
        0x1A1 => resource::get_named_resource,
        0x058 => crate::managers::utilities::bit_and,
        0x059 => crate::managers::utilities::bit_xor,
        0x05A => crate::managers::utilities::bit_not,
        0x05B => crate::managers::utilities::bit_or,
        0x05C => crate::managers::utilities::bit_shift,
        0x05D => crate::managers::utilities::bit_tst,
        0x05E => crate::managers::utilities::bit_set,
        0x05F => crate::managers::utilities::bit_clr,
        0x060 => event::wait_next_event,
        0x062 => quickdraw::fore_color,
        0x063 => quickdraw::back_color,
        0x050 => crate::devices::init_cursor,
        0x051 => crate::devices::set_cursor,
        0x052 => crate::devices::hide_cursor,
        0x053 => crate::devices::show_cursor,
        0x055 => crate::devices::shield_cursor,
        0x056 => crate::devices::obscure_cursor,
        0x06A => crate::managers::utilities::hi_word,
        0x06B => crate::managers::utilities::lo_word,
        0x06D => quickdraw::init_port,
        0x070 => quickdraw::local_to_global,
        0x071 => quickdraw::global_to_local,
        0x06E => quickdraw::init_graf,
        0x06F => quickdraw::open_port,
        0x073 => quickdraw::set_port,
        0x074 => quickdraw::get_port,
        0x07D => quickdraw::close_port,
        0x0EF => quickdraw::scroll_rect,
        0x075 => quickdraw::set_port_bits,
        0x076 => quickdraw::port_size,
        0x078 => quickdraw::set_origin,
        0x079 => quickdraw::set_clip,
        0x07A => quickdraw::get_clip,
        0x07B => quickdraw::clip_rect,
        0x07C => quickdraw::back_pat,
        0x083 => text::draw_char,
        0x084 => text::draw_string,
        0x085 => text::draw_text,
        0x086 => text::text_width_trap,
        0x087 => text::text_font,
        0x088 => text::text_face,
        0x089 => text::text_mode,
        0x08A => text::text_size,
        0x08B => text::get_font_info,
        0x08C => text::string_width,
        0x08D => text::char_width,
        0x08E => text::space_extra,
        0x091 => quickdraw::line_to_trap,
        0x092 => quickdraw::line_by,
        0x093 => quickdraw::move_to,
        0x094 => quickdraw::move_by,
        0x096 => quickdraw::hide_pen,
        0x097 => quickdraw::show_pen,
        0x09A => quickdraw::get_pen,
        0x098 => quickdraw::get_pen_state,
        0x099 => quickdraw::set_pen_state,
        0x09B => quickdraw::pen_size,
        0x09C => quickdraw::pen_mode,
        0x09D => quickdraw::pen_pat,
        0x09E => quickdraw::pen_normal,
        0x0A0 => quickdraw::std_rect,
        0x0A1 => quickdraw::frame_rect,
        0x0A2 => quickdraw::paint_rect,
        0x0A3 => quickdraw::erase_rect,
        0x0A4 => quickdraw::invert_rect,
        0x0A5 => quickdraw::fill_rect,
        0x0B6 => quickdraw::std_oval,
        0x0B7 => quickdraw::frame_oval,
        0x0B8 => quickdraw::paint_oval,
        0x0B9 => quickdraw::erase_oval,
        0x0BA => quickdraw::invert_oval,
        0x0BB => quickdraw::fill_oval,
        0x0C6 => quickdraw::frame_poly,
        0x038 => quickdraw::calc_mask,
        0x0EB => quickdraw::std_bits,
        0x039 => quickdraw::seed_fill,
        0x0C7 => quickdraw::paint_poly,
        0x0C8 => quickdraw::erase_poly,
        0x0C9 => quickdraw::invert_poly,
        0x0CA => quickdraw::fill_poly,
        0x0CB => quickdraw::open_poly,
        0x0CC => quickdraw::close_poly,
        0x0CD => quickdraw::kill_poly,
        0x0CE => quickdraw::offset_poly,
        0x0D1 => quickdraw::std_rgn,
        0x0D2 => quickdraw::frame_rgn,
        0x0D3 => quickdraw::paint_rgn,
        0x0D4 => quickdraw::erase_rgn,
        0x0D5 => quickdraw::invert_rgn,
        0x0D6 => quickdraw::fill_rgn,
        0x095 => trap_manager::shut_down,
        0x09F => trap_manager::unimplemented,
        0x0A6 => quickdraw::equal_rect,
        0x0AC => quickdraw::pt2_rect,
        0x0A7 => quickdraw::set_rect,
        0x0A8 => quickdraw::offset_rect,
        0x0A9 => quickdraw::inset_rect,
        0x0AA => quickdraw::sect_rect,
        0x0AB => quickdraw::union_rect,
        0x0AD => quickdraw::pt_in_rect,
        0x14E => quickdraw::pin_rect,
        0x14F => quickdraw::delta_point,
        0x0AE => quickdraw::empty_rect,
        0x0D8 => quickdraw::new_rgn,
        0x0AF => quickdraw::std_rrect,
        0x0B0 => quickdraw::frame_round_rect,
        0x0B1 => quickdraw::paint_round_rect,
        0x0B2 => quickdraw::erase_round_rect,
        0x0B3 => quickdraw::invert_round_rect,
        0x0B4 => quickdraw::fill_round_rect,
        0x0D9 => quickdraw::dispose_rgn,
        0x0DA => quickdraw::open_rgn,
        0x0DB => quickdraw::close_rgn,
        0x0DC => quickdraw::copy_rgn,
        0x0DD => quickdraw::set_empty_rgn,
        0x0DE => quickdraw::set_rect_rgn,
        0x0DF => quickdraw::rect_rgn,
        0x0E0 => quickdraw::offset_rgn,
        0x0E1 => quickdraw::inset_rgn,
        0x0E2 => quickdraw::empty_rgn,
        0x0E3 => quickdraw::equal_rgn,
        0x0E4 => quickdraw::sect_rgn,
        0x0E5 => quickdraw::union_rgn,
        0x0E6 => quickdraw::diff_rgn,
        0x0E7 => quickdraw::xor_rgn,
        0x0E8 => quickdraw::pt_in_rgn,
        0x0E9 => quickdraw::rect_in_rgn,
        0x0EC => quickdraw::copy_bits,
        0x110 => window::get_wmgr_port,
        0x0FD => crate::managers::print::pr_glue,
        0x104 => window::draw_grow_icon,
        0x112 => window::init_windows,
        0x113 => window::new_window,
        0x114 => window::dispose_window,
        0x12D => window::close_window,
        0x115 => window::show_window,
        0x116 => window::hide_window,
        0x119 => window::get_w_title,
        0x11A => window::set_w_title,
        0x11B => window::move_window,
        0x11C => window::hilite_window,
        0x11D => window::size_window,
        0x10B => window::clip_above,
        0x109 => window::calc_vis,
        0x10A => window::calc_vis_behind,
        0x10C => window::paint_one,
        0x10D => window::paint_behind,
        0x10E => window::save_old,
        0x10F => window::draw_new,
        0x120 => window::bring_to_front,
        0x11F => window::select_window,
        0x122 => window::begin_update,
        0x123 => window::end_update,
        0x124 => window::front_window,
        0x12C => window::find_window,
        0x127 => window::inval_rgn,
        0x128 => window::inval_rect,
        0x129 => window::valid_rgn,
        0x12A => window::valid_rect,
        0x130 => menu::init_menus,
        0x131 => menu::new_menu,
        0x133 => menu::append_menu,
        0x134 => menu::clear_menu_bar,
        0x135 => menu::insert_menu,
        0x136 => menu::delete_menu,
        0x137 => menu::draw_menu_bar,
        0x138 => menu::hilite_menu,
        0x139 => menu::enable_item,
        0x13A => menu::disable_item,
        0x13D => menu::menu_select,
        0x13E => menu::menu_key,
        0x141 => menu::get_item_style,
        0x142 => menu::set_item_style,
        0x132 => menu::dispose_menu,
        0x13F => menu::get_item_icon,
        0x143 => menu::get_item_mark,
        0x144 => menu::set_item_mark,
        0x145 => menu::check_item,
        0x146 => menu::get_item,
        0x147 => menu::set_item,
        0x148 => menu::calc_menu_size,
        0x149 => menu::get_m_handle,
        0x14B => dialog::plot_icon,
        0x14D => menu::append_res_menu,
        0x150 => menu::count_m_items,
        0x154 => control::new_control,
        0x155 => control::dispose_control,
        0x156 => control::kill_controls,
        0x157 => control::show_control,
        0x158 => control::hide_control,
        0x159 => control::move_control,
        0x15A => control::get_c_ref_con,
        0x15B => control::set_c_ref_con,
        0x15C => control::size_control,
        0x15D => control::hilite_control,
        0x15E => control::get_c_title,
        0x15F => control::set_c_title,
        0x160 => control::get_ctl_value,
        0x161 => control::get_ctl_min,
        0x162 => control::get_ctl_max,
        0x163 => control::set_ctl_value,
        0x164 => control::set_ctl_min,
        0x165 => control::set_ctl_max,
        0x166 => control::test_control,
        0x19C => resource::count_resources,
        0x195 => resource::init_resources,
        0x19D => resource::get_ind_resource,
        0x19E => resource::count_types,
        0x19F => resource::get_ind_type,
        0x00D => resource::count1_resources,
        0x00E => resource::get1_ind_resource,
        0x00F => resource::get1_ind_type,
        0x01C => resource::count1_types,
        0x179 => dialog::could_dialog,
        0x189 => dialog::could_alert,
        0x18A => dialog::free_alert,
        0x152 => menu::delete_menu_item,
        0x03A => window::zoom_window,
        0x153 => control::update_controls,
        0x1E5 | 0x1E6 => crate::managers::package::init_pack,
        0x17A => dialog::free_dialog,
        0x168 => control::track_control,
        0x169 => control::draw_controls,
        0x16A => control::get_ctl_action,
        0x16B => control::set_ctl_action,
        0x16C => control::find_control,
        0x16D => control::draw1_control,
        0x170 => event::get_next_event,
        0x172 => crate::devices::get_mouse,
        0x173 => crate::devices::still_down,
        0x174 => crate::devices::button,
        0x175 => crate::devices::tick_count,
        0x176 => crate::devices::get_keys,
        0x177 => crate::devices::wait_mouse_up,
        0x171 => event::event_avail,
        0x192 => resource::detach_resource,
        0x19B => resource::set_res_load,
        0x1C4 => resource::open_rf_perm,
        0x1AF => resource::res_error,
        0x1AB => resource::add_resource,
        0x1C6 => crate::devices::seconds_to_date,
        0x1C7 => crate::devices::date_to_seconds,
        0x1B1 => resource::create_res_file,
        0x1A4 => resource::home_res_file,
        0x1BA => resource::get_string,
        0x1BC => resource::get_picture,
        0x1A5 => resource::size_resource,
        0x1A6 => resource::get_res_attrs,
        0x1A7 => resource::set_res_attrs,
        0x0F6 => crate::managers::picture::draw_picture,
        0x080 => quickdraw::set_pt,
        0x07E => quickdraw::add_pt,
        0x069 => crate::managers::utilities::fix_ratio,
        0x066 => crate::managers::utilities::stuff_hex,
        0x068 => crate::managers::utilities::fix_mul,
        0x06C => crate::managers::utilities::fix_round,
        0x0F9 => quickdraw::map_pt,
        0x0FA => quickdraw::map_rect,
        0x0FB => quickdraw::map_rgn,
        0x07F => quickdraw::sub_pt,
        0x081 => quickdraw::equal_pt,
        0x1A2 => resource::load_resource,
        0x1A8 => resource::get_res_info,
        0x1A9 => resource::set_res_info,
        0x021 => resource::max_size_rsrc,
        0x117 => window::get_w_ref_con,
        0x118 => window::set_w_ref_con,
        0x199 => resource::update_res_file,
        0x1AA | 0x1B0 => resource::changed_resource,
        0x194 => resource::cur_res_file,
        0x197 => resource::open_res_file,
        0x198 => resource::use_res_file,
        0x19A => resource::close_res_file,
        0x1A0 => resource::get_resource,
        0x1A3 => resource::release_resource,
        0x17C => dialog::get_new_dialog,
        0x17E => dialog::sel_i_text,
        0x181 => dialog::draw_dialog,
        0x178 => dialog::update_dialog,
        0x182 => dialog::close_dialog,
        0x184 => dialog::find_d_item,
        0x183 => dialog::dispose_dialog,
        0x185 => dialog::alert_plain,
        0x186 => dialog::stop_alert,
        0x187 => dialog::note_alert,
        0x188 => dialog::caution_alert,
        0x18B => dialog::param_text,
        0x18D => dialog::get_d_item,
        0x18E => dialog::set_d_item,
        0x18F => dialog::set_i_text,
        0x190 => dialog::get_i_text,
        0x191 => dialog::modal_dialog,
        0x18C => dialog::error_sound,
        0x17D => dialog::new_dialog_trap,
        0x1E0 => crate::managers::utilities::munger,
        0x027 => dialog::hide_d_item,
        0x028 => dialog::show_d_item,
        0x0B5 => crate::managers::script::script_util,
        0x11E => window::track_go_away,
        0x105 => window::drag_gray_rgn,
        0x125 => window::drag_window,
        0x180 => dialog::dialog_select,
        0x17F => dialog::is_dialog_event,
        0x1C8 => crate::devices::sys_beep,
        0x1C0 => menu::get_new_m_bar,
        0x1BE => control::get_new_control,
        0x103 => text::set_font_lock,
        0x034 => text::set_f_scale_disable,
        0x014 => text::set_fract_enable,
        0x108 => window::show_hide,
        0x009 => control::get_c_variant,
        0x00A => window::get_w_variant,
        0x106 => crate::managers::utilities::new_string,
        0x107 => crate::managers::utilities::set_string,
        0x026 => menu::insert_menu_item,
        0x001 => crate::managers::sound::snd_dispose_channel,
        0x002 => crate::managers::sound::snd_add_modifier,
        0x003 => crate::managers::sound::snd_do_command,
        0x004 => crate::managers::sound::snd_do_immediate,
        0x005 => crate::managers::sound::snd_play,
        0x006 => crate::managers::sound::snd_control,
        0x007 => crate::managers::sound::snd_new_channel,
        0x018 => crate::managers::fixmath::fix_atan2,
        0x0BC => crate::managers::fixmath::slope_from_angle,
        0x0C4 => crate::managers::fixmath::angle_from_slope,
        0x04A => crate::managers::fixmath::frac_mul,
        0x04B => crate::managers::fixmath::frac_div,
        0x04D => crate::managers::fixmath::fix_div,
        0x043 => crate::managers::fixmath::fix2x,
        0x044 => crate::managers::fixmath::x2fix,
        0x045 => crate::managers::fixmath::frac2x,
        0x046 => crate::managers::fixmath::x2frac,
        0x04E => menu::get_item_cmd,
        0x04F => menu::set_item_cmd,
        0x013 => textedit::te_auto_view,
        0x101 => text::fm_swap_font,
        0x102 => text::real_font,
        0x100 => text::get_f_num,
        0x0FF => text::get_font_name,
        0x077 => quickdraw::move_port_to,
        0x061 => quickdraw::random,
        0x0EA => trap_manager::set_std_procs,
        0x13B => menu::get_menu_bar,
        0x13C => menu::set_menu_bar,
        0x17B => dialog::init_dialogs,
        0x1B2 => crate::managers::device::system_event,
        0x1B3 => crate::managers::device::system_click,
        0x1B4 => crate::managers::device::system_task,
        0x1B5 => crate::managers::device::system_menu,
        0x1B6 => crate::managers::device::open_desk_acc,
        0x1B7 => crate::managers::device::close_desk_acc,
        0x1C2 => crate::managers::device::system_edit,
        0x1B8 => resource::get_pattern,
        0x1B9 => crate::devices::get_cursor,
        0x1BB => dialog::get_icon,
        0x1BD => window::get_new_window,
        0x1BF => menu::get_menu,
        0x1CB => textedit::te_get_text,
        0x1CD => textedit::te_dispose,
        0x1CC => textedit::te_init,
        0x1CE => textedit::text_box,
        0x1CF => textedit::te_set_text,
        0x1D0 => textedit::te_cal_text,
        0x1D1 => textedit::te_set_select_trap,
        0x1D2 => textedit::te_new,
        0x1D3 => textedit::te_update,
        0x1D7 => textedit::te_delete,
        0x1D8 => textedit::te_activate,
        0x1D9 => textedit::te_deactivate,
        0x1DA => textedit::te_idle,
        0x1DC => textedit::te_key,
        0x1DE => textedit::te_insert,
        0x1DF => textedit::te_set_just,
        0x1E7..=0x1EE => crate::managers::package::taken_before,
        0x1E1 => crate::managers::utilities::hand_to_hand,
        0x1E2 => crate::managers::utilities::ptr_to_x_hand,
        0x1E3 => crate::managers::utilities::ptr_to_hand,
        0x1E4 => crate::managers::utilities::hand_and_hand,
        0x1EF => crate::managers::utilities::ptr_and_hand,
        0x1F9 => crate::managers::scrap::info_scrap,
        0x1FA => crate::managers::scrap::unload_scrap,
        0x1FB => crate::managers::scrap::load_scrap,
        0x1FC => crate::managers::scrap::zero_scrap,
        0x1FD => crate::managers::scrap::get_scrap,
        0x1F0 => segment::load_seg,
        0x1F2 => crate::managers::disk::launch,
        0x1F4 => trap_manager::exit_to_shell,
        0x1F1 => segment::unload_seg,
        0x1C9 => trap_manager::sys_error,
        0x1F5 => trap_manager::get_app_parms,
        _ => return None,
    })
}

/// The function answering an OS trap, by number.
fn os(number: u8) -> Option<Os> {
    Some(match number {
        0x00 => file::open,
        0x01 => file::close,
        0x02 => file::read,
        0x03 => file::write,
        0x04 => crate::managers::device::control,
        0x05 => crate::managers::device::status,
        0x07 => file::get_vol_info,
        0x0A => file::open_rf,
        0x0C => file::get_file_info,
        0x11 => file::get_eof,
        0x14 => file::get_vol,
        0x15 => file::set_vol,
        0x18 => file::get_fpos,
        0x44 => file::set_fpos,
        0x60 => file::hfs_dispatch,
        0x08 => file::create,
        0x09 => file::delete,
        0x0B => file::rename,
        0x0D => file::set_file_info,
        0x45 => file::flush_file,
        0x12 => file::set_eof,
        0x0F => file::mount_vol,
        0x13 => file::flush_vol,
        0x66 => memory::new_empty_handle,
        0xFC => crate::managers::resmap::check_load,
        0x1B => memory::set_zone,
        0x4C => memory::compact_mem,
        0x4D => memory::purge_mem,
        0x62 => memory::purge_space,
        0x65 => memory::stack_space,
        0x06 => crate::managers::device::kill_io,
        0x33 => crate::managers::vbl::v_install,
        0x34 => crate::managers::vbl::v_remove,
        0x26 => memory::handle_zone,
        0x54 => crate::managers::utilities::upr_string,
        0x4B => memory::set_grow_zone,
        0x3C => crate::managers::utilities::cmp_string,
        0x50 => crate::managers::utilities::rel_string,
        0x27 => memory::realloc_handle,
        0x2B => memory::empty_handle,
        0x1C => memory::free_mem,
        0x1D => memory::max_mem,
        0x61 => memory::max_block,
        0x1A => memory::get_zone,
        0x40 => memory::reserve_mem,
        0x2D => memory::set_appl_limit,
        0xAD => crate::managers::gestalt::gestalt,
        0x38 => crate::devices::write_param,
        0x39 => crate::devices::read_date_time,
        0x19 => memory::init_zone,
        0x51 => crate::devices::read_xpram,
        0x52 => crate::devices::write_xpram,
        0x1E => memory::new_ptr,
        0x1F => memory::dispose_ptr,
        0x22 => memory::new_handle,
        0x23 => memory::dispose_handle,
        0x24 => memory::set_handle_size,
        0x25 => memory::get_handle_size,
        0x20 => memory::set_ptr_size,
        0x21 => memory::get_ptr_size,
        0x58 => crate::managers::time::ins_time,
        0x59 => crate::managers::time::rmv_time,
        0x5A => crate::managers::time::prime_time,
        0x28 => memory::recover_handle,
        0x29 => memory::h_lock,
        0x2A => memory::h_unlock,
        0x2E => memory::block_move,
        0x36 => memory::more_masters,
        0x49 => memory::h_purge,
        0x4A => memory::h_no_purge,
        0x63 => memory::max_appl_zone,
        0x64 => memory::move_h_hi,
        0x69 => memory::h_get_state,
        0x6A => memory::h_set_state,
        0x2F => event::post_event,
        0x30 => event::os_event_avail,
        0x31 => event::get_os_event,
        0x32 => event::flush_events,
        0x3B => crate::devices::delay,
        0x46 => trap_manager::get_trap_address,
        0x90 => trap_manager::sys_environs,
        0x47 => trap_manager::set_trap_address,
        0x55 => memory::strip_address,
        0x5E => crate::managers::notification::nm_install,
        0x5F => crate::managers::notification::nm_remove,
        _ => return None,
    })
}

/// Whether a function answers a trap word.
pub fn answers(word: u16) -> bool {
    match Trap::decode(word) {
        Some(Trap::Os { number, .. }) => os(number).is_some(),
        Some(Trap::Toolbox { number, .. }) => {
            toolbox(number % TOOLBOX_ENTRIES).is_some()
                || toolbox_selector(number % TOOLBOX_ENTRIES).is_some()
        }
        None => false,
    }
}

/// A selector's trap: it reads its selector and its arguments itself.
type SelectorFn = fn(&mut Mac) -> Result<(), Stop>;

/// The toolbox traps called by a selector, each answering for itself.
fn toolbox_selector(number: u16) -> Option<SelectorFn> {
    Some(match number {
        0x000 => crate::managers::sound::sound_dispatch,
        0x015 => crate::managers::scsi::scsi_dispatch,
        0x032 => toolbox_flush_events,
        0x16E => crate::managers::queue::dequeue,
        0x16F => crate::managers::queue::enqueue,
        _ => return None,
    })
}

/// `FlushEvents` by the Toolbox's table (`$A832`): its masks in D0 and its
/// count back there, as the OS trap's, the stack left as it is -- the ROM
/// has the same routine at both [read out: `trapsurv`, `$0040280A` for
/// `$A032` and `$A832`].
fn toolbox_flush_events(mac: &mut Mac) -> Result<(), Stop> {
    event::flush_events(mac, 0)
}

/// The kept trap a word names, flag bits aside.
fn kept(word: u16) -> Option<&'static crate::traps::Kept> {
    let trap = Trap::decode(word)?;
    KEPT.iter().find(|k| match (Trap::decode(k.word), trap) {
        (Some(Trap::Os { number: a, .. }), Trap::Os { number: b, .. }) => a == b,
        (Some(Trap::Toolbox { number: a, .. }), Trap::Toolbox { number: b, .. }) => {
            a % TOOLBOX_ENTRIES == b % TOOLBOX_ENTRIES
        }
        _ => false,
    })
}

/// Runs a trap's function, the PC already past the trap (or at the
/// caller, for a stub reached through its address).
pub fn call(mac: &mut Mac, word: u16) -> Result<(), Stop> {
    mac.calls.push(word);
    let trap = Trap::decode(word).expect("a trap word");
    let kept = kept(word);
    match trap {
        Trap::Os { number, flags, .. } => {
            if let Some(f) = os(number) {
                f(mac, flags)?;
            } else {
                let Some(k) = kept else {
                    return Err(Stop::Unimplemented(word, ""));
                };
                *mac.stubbed.entry(k.word).or_default() += 1;
                mac.cpu.registers.d[0] = 0;
            }
            // The OS trap dispatcher returns by way of `TST.W D0`, so a
            // caller may branch on the result at once [read out: the
            // System's `MBDF` does, after `NewHandle`].
            let d0 = mac.cpu.registers.d[0] as u16;
            let mut sr = mac.cpu.registers.sr & !0x0F;
            if d0 == 0 {
                sr |= 0x04;
            }
            if d0 & 0x8000 != 0 {
                sr |= 0x08;
            }
            mac.cpu.registers.sr = sr;
            Ok(())
        }
        Trap::Toolbox { number, .. } => {
            let Some(k) = kept else {
                return Err(Stop::Unimplemented(word, ""));
            };
            // A selector's trap reads its selector and takes its arguments
            // off the stack itself.
            if k.convention == Convention::Selector
                && let Some(f) = toolbox_selector(number % TOOLBOX_ENTRIES)
            {
                return f(mac);
            }
            let Convention::Stack { pops, returns } = k.convention else {
                return Err(Stop::Unsupported(format!(
                    "{} is not called by the stack",
                    k.name
                )));
            };
            let sp = mac.cpu.registers.sp();
            let mut args = Args {
                sp,
                left: u32::from(pops),
            };
            let answer = if let Some(f) = toolbox(number % TOOLBOX_ENTRIES) {
                f(mac, &mut args)?
            } else {
                *mac.stubbed.entry(k.word).or_default() += 1;
                match returns {
                    0 => Answer::Nothing,
                    2 => Answer::Word(0),
                    _ => Answer::Long(0),
                }
            };
            // Off with the arguments, the answer in the room left for it.
            let result = sp + u32::from(pops);
            match answer {
                Answer::Nothing => {}
                Answer::Boolean(b) => mac.set_byte(result, u8::from(b)),
                Answer::Word(w) => mac.set_word(result, w),
                Answer::Long(l) => mac.set_long(result, l),
            }
            // A function may have moved the stack itself (none does yet).
            if mac.cpu.registers.sp() == sp {
                mac.cpu.registers.set_sp(result);
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `KEPT` says a trap is answered exactly where a function answers it,
    /// and every function's trap is kept.
    #[test]
    fn kept_and_answered_agree() {
        for k in KEPT {
            assert_eq!(answers(k.word), !k.stub, "{} (${:04X})", k.name, k.word);
        }
        for n in 0..=0xFFu8 {
            if os(n).is_some() {
                assert!(
                    kept(0xA000 | u16::from(n)).is_some(),
                    "OS ${n:02X} answered but not kept"
                );
            }
        }
        for n in 0..TOOLBOX_ENTRIES {
            if toolbox(n).is_some() {
                assert!(
                    kept(0xA800 | n).is_some(),
                    "Toolbox ${n:03X} answered but not kept"
                );
            }
        }
    }
}
